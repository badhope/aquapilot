
(() => {
  "use strict";
  const $ = (selector, root = document) => root.querySelector(selector);
  const $$ = (selector, root = document) => Array.from(root.querySelectorAll(selector));
  const clone = (value) => JSON.parse(JSON.stringify(value));
  const esc = (value) => String(value ?? "").replace(/[&<>"']/g, (ch) => ({"&":"&amp;","<":"&lt;",">":">","\"":"&quot;","'":"&#39;"}[ch]));
  const num = (value, fallback = 0) => {
    if (value === null || value === undefined || value === "") return fallback;
    const parsed = Number(value);
    return Number.isFinite(parsed) ? parsed : fallback;
  };
  const finiteNumber = (value) =>
    value !== null && value !== undefined && value !== "" && Number.isFinite(Number(value));
  const fmt = (value, digits = 2) => finiteNumber(value) ? Number(value).toFixed(digits) : "—";
  const nowName = () => {
    const d = new Date();
    const p = (n) => String(n).padStart(2, "0");
    return `ui-${d.getFullYear()}${p(d.getMonth()+1)}${p(d.getDate())}-${p(d.getHours())}${p(d.getMinutes())}`;
  };
  const isParallelModel = (model) => model === "asm2d-parallel";
  const isVisualModel = (model) => model === "asm2d" || model === "asm2d-parallel" || model === "asm2d-adm1-loop";
  const isTopologyModel = (model) => model === "asm1";
  const isDaysModel = (model) => model === "adm1" || model === "sludge-line";

  const state = {
    presets: [],
    topologies: [],
    defaultPreset: null,
    presetId: null,
    model: "asm2d",
    train: 0,
    config: null,
    name: "",
    durationMin: 43200,
    dtMin: 1,
    sampleEveryMin: 360,
    sludgeDays: 30,
    sludgeDtDays: 0.002,
    selected: { type: "reactor", index: 0 },
    activeId: null,
    lastQueueId: null,
    autoLoadTried: false,
    booted: false,
    studyId: null,
    studySeq: 0,
    tab: "run",
    aiSub: "graph",
    indSub: "safety",
    benchSub: "bench",
    compact: false,
    graphFilter: "all",
    graphCy: null,
    graphDetails: {},
    graphActions: [],
    graphKnowledge: [],
    graphStrategies: [],
    graphFetchedAt: 0,
    graphFetchError: "",
    graphSeq: 0,
    graphNotes: { knowledge: 0, strategies: 0 },
    detailSeq: 0,
    exp: null,
    samples: [],
    chartMetric: "cod",
    source: null,
    busy: false,
    authRequired: null,
    role: null,
    accountsEnabled: false,
    registrationEnabled: false,
    guestRead: false,
    user: null,
    accountBusy: false,
    studyBusy: false,
    studyCancelling: false,
    aiCycles: [],
    aiCycleId: null,
    aiDetail: null,
    aiDetailId: null,
    aiDetailSeq: 0,
    aiViewCycle: null,
    aiPlanPreview: null,
    aiPlanSeq: 0,
    aiFollowLatest: true,
    aiBusy: false,
    aiPollTimer: null,
    mpcBusy: false,
    autolabBusy: false,
    knowledgeBusy: false,
    fieldPending: [],
    fieldState: null,
    fieldBusy: false,
    assets: null,
    assetOrders: [],
    assetBusy: false,
    assetArm: null,
    spareParts: null,
    spareBusy: false,
    spareArm: null,
    orderBusy: false,
    orderArm: null,
    assetEsdBusy: false,
    assetEsdArm: null,
    estRuns: [],
    estRunId: null,
    estDetail: null,
    estSeq: 0,
    estBusy: false,
    estLoopBusy: false,
    estLoopCycleId: null,
    estLoopDetail: null,
    estLoopTimer: null,
    estChartKey: null,
    benchmarks: null,
    benchOpen: null,
    datasets: [],
    datasetId: null,
    datasetDetail: null,
    datasetsBusy: false,
    calJobs: [],
    calJobId: null,
    calDetail: null,
    calSeq: 0,
    calBusy: false,
    calPollTimer: null,
    mlSub: "data",
    mlDatasets: [],
    mlDatasetId: null,
    mlDatasetDetail: null,
    mlDatasetsBusy: false,
    mlTrainDatasetId: null,
    mlRuns: [],
    mlRunId: null,
    mlRunDetail: null,
    mlRunsBusy: false,
    mlSplitPreview: null,
    mlPollTimer: null,
    mlExperiments: [],
    mlTemplates: null,
    workflows: [],
    workflowId: null,
    wfDraft: null,
    wfCy: null,
    wfSelectedNode: null,
    wfSelectedEdge: null,
    wfConnectMode: false,
    wfConnectFrom: null,
    wfRunId: null,
    wfRun: null,
    wfRuns: [],
    wfBusy: false,
    wfDirty: false,
    mlPredictRunId: null,
    mlDevice: null,
    mlDeviceBusy: false,
    topologyValidationSeq: 0,
    topologyValidationTimer: null,
    topologyHistory: [],
    topologyFuture: [],
    industrial: {points: [], adapters: [], last: null, mqttRuntime: null, opcuaRuntime: null, auditForbidden: false, writing: false},
  };

  const SCENARIOS = [
    { id: "standard", label: "标准 A2O", tone: "", apply: (plant) => {
      plant.influent.flow_m3_h = 1000;
      plant.reactors.forEach((r) => { r.temperature_c = 20; });
    }},
    { id: "storm", label: "高流量冲击", tone: "warn", apply: (plant) => { plant.influent.flow_m3_h = 1500; }},
    { id: "lowdo", label: "低 DO 胁迫", tone: "warn", apply: (plant) => {
      plant.reactors.filter((r) => r.kind === "aerobic").forEach((r) => { r.kla_h = 120; r.do_setpoint = 1.0; });
    }},
    { id: "winter", label: "冬季 12°C", tone: "warn", apply: (plant) => { plant.reactors.forEach((r) => { r.temperature_c = 12; }); }},
    { id: "pacroff", label: "PAC 停加", tone: "warn", apply: (plant) => { if (plant.pac) plant.pac.dose_mg_l = 0; }},
    { id: "bypass", label: "过滤旁路", tone: "warn", apply: (plant) => { if (plant.tertiary) { plant.tertiary.tss_removal_fraction = 0; plant.tertiary.po4_removal_fraction = 0; } }},
    { id: "anaerobic", label: "厌氧扩容", tone: "", apply: (plant) => { if (plant.reactors[0]) plant.reactors[0].volume_m3 = 6000; }},
    { id: "reset", label: "回到预设", tone: "", apply: () => { loadPreset(state.presetId || state.defaultPreset); }},
  ];

  function getParallelTrains() {
    if (!state.config || !isParallelModel(state.model)) return null;
    return Array.isArray(state.config.trains) ? state.config.trains : null;
  }

  function trainLabel(index = state.train) {
    return `系列 ${String.fromCharCode(65 + Math.max(0, Number(index) || 0))}`;
  }

  function getPlant() {
    if (!state.config) return null;
    if (isParallelModel(state.model)) {
      const trains = getParallelTrains();
      if (!trains || !trains.length) return null;
      return trains[Math.min(Math.max(0, state.train), trains.length - 1)] || null;
    }
    return state.model === "asm2d-adm1-loop" ? state.config.plant : state.config;
  }

  function getTopology() {
    if (!state.config || !isTopologyModel(state.model)) return null;
    return Array.isArray(state.config.units) ? state.config : null;
  }

  function topologyUnit(id) {
    return getTopology()?.units?.find((unit) => unit.id === id) || null;
  }

  function topologyType(unit) {
    return unit?.type || "reactor";
  }

  function topologySelectedUnit() {
    if (!state.selected || state.selected.type !== "unit") return null;
    return topologyUnit(state.selected.id);
  }

  function reactorName(index) {
    const reactor = getPlant()?.reactors?.[Number(index)];
    return reactor ? (reactor.name || reactor.id) : `#${index}`;
  }

  function setPath(path, value) {
    if (isTopologyModel(state.model)) { setTopologyPath(path, value); return; }
    const plant = getPlant();
    if (!plant) return;
    const parts = path.split(".");
    if (path.startsWith("reactor.")) {
      const reactor = plant.reactors[state.selected.index];
      if (!reactor) return;
      reactor[parts[1]] = value;
      if (parts[1] === "kind") {
        if (value !== "aerobic") { reactor.kla_h = 0; reactor.do_setpoint = 0; }
        else if (reactor.kla_h <= 0) { reactor.kla_h = 240; reactor.do_setpoint = 2; }
      }
      return;
    }
    if (path.startsWith("clarifier.")) {
      if (!plant.clarifier) return;
      plant.clarifier[parts[1]] = parts[1] === "ras_reactor" ? Math.max(0, Math.round(num(value, 0))) : value;
      return;
    }
    if (path.startsWith("influent.")) {
      let target = plant.influent;
      for (let i = 1; i < parts.length - 1; i++) target = target[parts[i]];
      target[parts[parts.length - 1]] = value;
      return;
    }
    if (path.startsWith("recycle.")) {
      const recycle = (plant.internal_recycles || [])[state.selected.index];
      if (!recycle) return;
      recycle[parts[1]] = ["from", "to"].includes(parts[1]) ? Math.max(0, Math.round(num(value, 0))) : value;
      return;
    }
    if (path.startsWith("pac.")) {
      if (!plant.pac) return;
      plant.pac[parts[1]] = parts[1] === "reactor" ? Math.max(0, Math.round(num(value, 0))) : value;
      return;
    }
    if (path.startsWith("tertiary.")) {
      if (plant.tertiary) plant.tertiary[parts[1]] = value;
    }
  }

  function modelLabel(model) {
    return ({asm2d: "ASM2d 整厂", "asm2d-parallel": "ASM2d 多系列", "asm2d-adm1-loop": "ASM2d + ADM1 闭环", asm1: "ASM1 自由拓扑", adm1: "ADM1 消化器", "sludge-line": "泥线"})[model] || model;
  }

  function statusClass(status) {
    return ({queued: "queued", running: "running", cancelling: "cancelling", succeeded: "succeeded", partial: "partial", failed: "failed", cancelled: "cancelled", empty: "empty"})[status] || "";
  }

  const STATUS_LABELS = {idle: "未开始", queued: "排队中", running: "运行中", cancelling: "取消中", succeeded: "已完成", partial: "部分完成", failed: "失败", cancelled: "已取消", empty: "空"};

  function statusLabel(status) {
    return STATUS_LABELS[status] || String(status ?? "—");
  }

  const TAB_NAMES = ["run", "results", "topology", "studies", "ai", "est", "bench", "industrial", "ml"];
  const TAB_TITLES = {run: "运行实验", results: "实验结果", topology: "工艺编排", studies: "批量研究", ai: "AI 闭环", est: "状态估计", bench: "基准标定", industrial: "工业网关", ml: "ML 实验室"};
  const AI_SUBS = ["graph", "plan", "lab", "replay"];
  const IND_SUBS = ["safety", "assets", "gateway"];
  const BENCH_SUBS = ["bench", "data", "calib"];
  const ML_SUBS = ["data", "train", "registry", "flow"];
  const ML_MODEL_LABELS = {ridge: "Ridge 岭回归", mlp: "MLP 神经网络", random_forest: "随机森林"};
  const ML_SOURCE_LABELS = {synthetic_plant: "合成示例", uci_public: "UCI 公开集", dataset: "数据体检集", experiment: "实验样本", upload: "上传 CSV"};
  const WF_NODE_COLORS = {"data.load": "#0f766e", "data.split": "#397c94", "model.train": "#7a5aa6", "model.evaluate": "#b7791f", "control.gate": "#b54a4a", "model.register": "#2f855a", "audit.log": "#5d7884"};

  function switchMlSub(name, options = {}) {
    if (!ML_SUBS.includes(name)) name = "data";
    state.mlSub = name;
    $$("[data-ml-sub]").forEach((button) => {
      const on = button.dataset.mlSub === name;
      button.classList.toggle("active", on);
      button.setAttribute("aria-selected", on ? "true" : "false");
    });
    $$("[data-ml-group]").forEach((group) => group.classList.toggle("hidden", group.dataset.mlGroup !== name));
    if (state.booted && state.tab === "ml") {
      if (name === "data") loadMlDatasets({quiet: true}).catch(() => {});
      else if (name === "train") loadMlRuns({quiet: true}).catch(() => {});
      else if (name === "registry") { renderMlRegistry(); }
      else if (name === "flow") { ensureWorkflowLoaded().catch(() => {}); }
    }
    if (!options.keepScroll) {
      const nav = $("[data-tab-panel='ml'] .subnav");
      nav?.scrollIntoView({ behavior: "smooth", block: "start" });
    }
  }

  function switchAiSub(name, options = {}) {
    if (!AI_SUBS.includes(name)) name = "graph";
    state.aiSub = name;
    $$("[data-ai-sub]").forEach((button) => {
      const on = button.dataset.aiSub === name;
      button.classList.toggle("active", on);
      button.setAttribute("aria-selected", on ? "true" : "false");
    });
    $$("[data-ai-group]").forEach((group) => group.classList.toggle("hidden", group.dataset.aiGroup !== name));
    if (name === "graph") {
      requestAnimationFrame(() => loadKnowledgeGraph({ force: false }));
    } else if (name === "replay" && state.booted) {
      loadAiCycles({ quiet: false });
    } else if (name === "lab" && state.booted) {
      loadKnowledge();
    } else if (name === "plan" && state.booted && !state.aiPlanPreview) {
      loadAiPlanPreview({ quiet: true });
    }
    if (!options.keepScroll) {
      const nav = $("[data-tab-panel='ai'] .subnav");
      nav?.scrollIntoView({ behavior: "smooth", block: "start" });
    }
  }

  function switchIndSub(name) {
    if (!IND_SUBS.includes(name)) name = "safety";
    state.indSub = name;
    $$("[data-ind-sub]").forEach((button) => {
      const on = button.dataset.indSub === name;
      button.classList.toggle("active", on);
      button.setAttribute("aria-selected", on ? "true" : "false");
    });
    $$("[data-ind-group]").forEach((group) => group.classList.toggle("hidden", group.dataset.indGroup !== name));
  }

  function switchBenchSub(name) {
    if (!BENCH_SUBS.includes(name)) name = "bench";
    state.benchSub = name;
    $$("[data-bench-sub]").forEach((button) => {
      const on = button.dataset.benchSub === name;
      button.classList.toggle("active", on);
      button.setAttribute("aria-selected", on ? "true" : "false");
    });
    $$("[data-bench-group]").forEach((group) => group.classList.toggle("hidden", group.dataset.benchGroup !== name));
  }

  function switchTab(name, options = {}) {
    if (!TAB_NAMES.includes(name)) name = "run";
    state.tab = name;
    $$("[data-tab-panel]").forEach((panel) => panel.classList.toggle("hidden", panel.dataset.tabPanel !== name));
    $$("[data-tab]").forEach((button) => {
      const on = button.dataset.tab === name;
      button.classList.toggle("active", on);
      button.setAttribute("aria-selected", on ? "true" : "false");
      button.setAttribute("tabindex", on ? "0" : "-1");
    });
    try { sessionStorage.setItem("aquapilot-tab", name); } catch (_) {}
    if (!options.keepHash) history.replaceState(null, "", `#${name}`);
    document.title = `AquaPilot · ${TAB_TITLES[name]}`;
    if (!options.keepScroll) window.scrollTo(0, 0);
    if (name === "results" && !options.skipAutoLoad && !state.activeId && state.lastQueueId) loadDetail(state.lastQueueId, true);
    if (name === "industrial" && state.booted) loadIndustrial();
    if (name === "topology") updateFlowScrollHint();
    if (name === "studies" && state.booted) renderStudyBase();
    if (name === "ai" && state.booted) {
      switchAiSub(state.aiSub, { keepScroll: true });
      loadAiCycles();
      loadAiPlanPreview();
    }
    if (name === "industrial" && state.booted) switchIndSub(state.indSub);
    if (name === "est" && state.booted) loadEstimationTab({quiet: true});
    if (name === "bench") {
      switchBenchSub(state.benchSub);
      if (state.booted) loadBenchTab({quiet: true});
    }
    if (name === "ml") {
      switchMlSub(state.mlSub, { keepScroll: true });
      if (state.booted) loadMlTab({ quiet: true }).catch(() => {});
    }
  }

  function markQueueActive(id) {
    $$("#queue-list .queue-item").forEach((node) => node.classList.toggle("active", node.dataset.id === id));
  }

  function durationHint() {
    const days = state.durationMin / 1440;
    if (isDaysModel(state.model)) return `= ${fmt(state.durationMin, 0)} 分钟`;
    if (days >= 1) return `≈ ${days % 1 === 0 ? days.toFixed(0) : fmt(days, 1)} 天`;
    const hours = state.durationMin / 60;
    return hours >= 1 ? `≈ ${fmt(hours, 1)} 小时` : "";
  }

  function toast(message, type = "info") {
    const node = document.createElement("div");
    node.className = `toast ${type === "error" ? "error" : type === "warn" ? "warn" : ""}`;
    node.setAttribute("role", type === "error" ? "alert" : "status");
    node.textContent = message;
    $("#toasts").appendChild(node);
    setTimeout(() => node.remove(), type === "error" ? 7000 : 4200);
  }

  const SESSION_TOKEN_KEY = "aquapilot-session-token";
  function readSessionToken() {
    try { return localStorage.getItem(SESSION_TOKEN_KEY) || ""; } catch (_) { return ""; }
  }
  function writeSessionToken(token) {
    try {
      if (token) localStorage.setItem(SESSION_TOKEN_KEY, token);
      else localStorage.removeItem(SESSION_TOKEN_KEY);
    } catch (_) { /* storage disabled: keep the in-memory/session fallback */ }
  }

  function authHeaders(extra = {}) {
    const token = sessionStorage.getItem("aquapilot-token") || readSessionToken() || "";
    return { ...extra, ...(token ? { Authorization: `Bearer ${token}` } : {}) };
  }

  async function downloadWithAuth(path, filename) {
    const response = await fetch(path, { headers: authHeaders() });
    if (!response.ok) {
      if (response.status === 401) noteUnauthorized();
      const text = await response.text();
      throw new Error(`下载失败 ${response.status}: ${text.slice(0, 180)}`);
    }
    const blob = await response.blob();
    const url = URL.createObjectURL(blob);
    const anchor = document.createElement("a");
    anchor.href = url;
    anchor.download = filename || "download";
    document.body.appendChild(anchor);
    anchor.click();
    anchor.remove();
    setTimeout(() => URL.revokeObjectURL(url), 3000);
  }

  document.addEventListener("click", (event) => {
    const button = event.target.closest("[data-download]");
    if (!button) return;
    event.preventDefault();
    downloadWithAuth(button.dataset.download, button.dataset.filename)
      .catch((error) => toast(error.message, "error"));
  });

  const API_PUBLIC_PATHS = ["/api/health", "/api/auth-required", "/api/v1/presets", "/api/openapi.json", "/api/v1/datasets/public"];

  function isPublicApiPath(path) {
    const clean = String(path || "").split("?")[0];
    return API_PUBLIC_PATHS.some((prefix) => clean === prefix || (prefix.endsWith("/") && clean.startsWith(prefix)));
  }

  async function api(path, options = {}) {
    if (state.authRequired === true && !state.role && !isPublicApiPath(path)) {
      const error = new Error("尚未填写有效的访问令牌（Bearer Token），数据读取与操作已锁定。");
      error.problem = { status: 401, code: "unauthorized", detail: "尚未填写有效的访问令牌（Bearer Token），数据读取与操作已锁定。" };
      throw error;
    }
    const headers = authHeaders({ "Content-Type": "application/json", ...(options.headers || {}) });
    const response = await fetch(path, { ...options, headers });
    const text = await response.text();
    let body = null;
    try { body = text ? JSON.parse(text) : null; } catch (_) { body = text; }
    if (!response.ok) {
      if (response.status === 401) noteUnauthorized();
      const problem = body && typeof body === "object" ? body : { detail: String(body || response.statusText) };
      const fieldText = Array.isArray(problem.errors) ? `（${problem.errors.map((e) => `${e.field}: ${e.detail}`).join("；")}）` : "";
      const error = new Error(`${problem.code || response.status} · ${problem.detail || problem.title || response.statusText}${fieldText}`);
      error.problem = problem;
      throw error;
    }
    return body;
  }

  const ROLE_RANK = {guest: 1, viewer: 1, operator: 2, admin: 3};

  function hasRole(required) {
    // 鉴权没开（或探针还没返回）时按本地管理员处理；探针明确 required=true 才按角色收口。
    if (state.authRequired !== true) return true;
    return (ROLE_RANK[state.role] || 0) >= ROLE_RANK[required];
  }

  function applyRoleGates() {
    const canOperate = hasRole("operator");
    const roleLabel = state.role === "guest" ? "游客" : (state.role || "未填写");
    const tokenBtn = $("#set-token");
    const accountBtn = $("#account-btn");
    if (accountBtn && tokenBtn) {
      const useAccounts = state.accountsEnabled === true;
      accountBtn.classList.toggle("hidden", !useAccounts);
      tokenBtn.classList.toggle("hidden", useAccounts);
      if (useAccounts) {
        if (state.user) {
          accountBtn.textContent = `账号 · ${state.user.username}`;
          accountBtn.title = `已登录：${state.user.username}（${state.user.email || "无邮箱"}）；点击查看账号或退出`;
        } else {
          accountBtn.textContent = "登录 / 注册";
          accountBtn.title = state.authRequired === true ? "登录或注册后即可运行实验与使用全部功能" : "登录或注册账号";
        }
      }
    }
    if (tokenBtn) {
      tokenBtn.textContent = state.role ? `Token · ${state.role}` : "Token";
      tokenBtn.title = state.authRequired === true
        ? (state.role ? `已启用鉴权，当前角色 ${state.role}；点击更换 Token` : "已启用鉴权，还没有有效 Token；点击填写")
        : "服务端未启用鉴权（本地管理员）；点击仍可预设 Token";
    }
    setBusy(state.busy);
    $("#launch").title = canOperate ? "" : `当前角色 ${roleLabel} 只读，启动实验需要 operator`;
    const write = $("#gw-write");
    if (write) {
      write.disabled = state.industrial.writing === true || !canOperate;
      write.title = canOperate ? "" : `当前角色 ${roleLabel} 只读，写入设定点需要 operator`;
    }
    ["#field-policy-save", "#field-estop", "#field-clear-estop"].forEach((selector) => {
      const button = $(selector);
      if (button) {
        button.disabled = state.fieldBusy === true || !canOperate;
        button.title = canOperate ? "" : `当前角色 ${roleLabel} 只读，现场安全控制需要 operator`;
      }
    });
    const fieldPolicy = $("#field-policy");
    if (fieldPolicy) {
      fieldPolicy.disabled = state.fieldBusy === true || !canOperate;
      fieldPolicy.title = canOperate ? "" : `当前角色 ${roleLabel} 只读，修改现场策略需要 operator`;
    }
    const study = $("#study-create-btn");
    if (study) {
      study.disabled = state.studyBusy === true || !canOperate;
      study.title = canOperate ? "" : `当前角色 ${roleLabel} 只读，创建研究需要 operator`;
    }
    const cancel = $("#cancel-exp");
    if (cancel) {
      const terminal = state.exp && ["succeeded", "failed", "cancelled"].includes(state.exp.status);
      cancel.disabled = !canOperate || !state.exp || terminal;
      cancel.title = canOperate ? "" : `当前角色 ${roleLabel} 只读，取消实验需要 operator`;
    }
    const studyCancel = $("#study-cancel");
    if (studyCancel) {
      studyCancel.disabled = !canOperate || state.studyCancelling === true;
      studyCancel.title = canOperate ? "" : `当前角色 ${roleLabel} 只读，取消研究需要 operator`;
    }
    const aiStart = $("#ai-start");
    if (aiStart) {
      aiStart.disabled = state.aiBusy === true || !canOperate;
      aiStart.title = canOperate ? "" : `当前角色 ${roleLabel} 只读，启动 AI 闭环需要 operator`;
      updateAiStartLabel();
    }
    ["#mpc-solve", "#mpc-pareto"].forEach((selector) => {
      const button = $(selector);
      if (button) {
        button.disabled = state.mpcBusy === true || !canOperate;
        button.title = canOperate ? "" : `当前角色 ${roleLabel} 只读，求解 MPC 需要 operator`;
      }
    });
    const autolabRun = $("#autolab-run");
    if (autolabRun) {
      autolabRun.disabled = state.autolabBusy === true || !canOperate;
      autolabRun.title = canOperate ? "" : `当前角色 ${roleLabel} 只读，运行自动实验需要 operator`;
    }
    const knowledgeBackfill = $("#knowledge-backfill");
    if (knowledgeBackfill) {
      knowledgeBackfill.disabled = state.knowledgeBusy === true || !canOperate;
      knowledgeBackfill.title = canOperate ? "" : `当前角色 ${roleLabel} 只读，归集历史记录需要 operator`;
    }
    $$("[data-field-confirm], [data-field-reject]").forEach((button) => {
      button.disabled = state.fieldBusy === true || !canOperate;
      button.title = canOperate ? "" : `当前角色 ${roleLabel} 只读，确认现场写入需要 operator`;
    });
    if (state.assets || state.spareParts) renderAssets();
    ["#ds-import", "#cal-create", "#cal-auto"].forEach((selector) => {
      const button = $(selector);
      if (button) {
        button.disabled = state.datasetsBusy === true || state.calBusy === true || !canOperate;
        button.title = canOperate ? "" : `当前角色 ${roleLabel} 只读，此操作需要 operator`;
      }
    });
    const estRun = $("#est-run");
    if (estRun) {
      estRun.disabled = state.estBusy === true || !canOperate;
      estRun.title = canOperate ? "" : `当前角色 ${roleLabel} 只读，运行状态估计需要 operator`;
    }
    const estLoop = $("#est-verify-loop");
    if (estLoop) {
      estLoop.disabled = state.estLoopBusy === true || !canOperate;
      estLoop.title = canOperate ? "" : `当前角色 ${roleLabel} 只读，启动 AI 闭环验收需要 operator`;
    }
    $$("[data-cal-cancel]").forEach((button) => {
      button.disabled = !canOperate;
      button.title = canOperate ? "" : `当前角色 ${roleLabel} 只读，取消标定需要 operator`;
    });
  }

  function setBusy(value) {
    state.busy = value;
    const canOperate = hasRole("operator");
    $("#launch").disabled = value || !canOperate;
    $("#launch-state").textContent = value ? "SUBMITTING" : (canOperate ? "READY" : (state.role === "guest" ? "登录后可用" : "需 OPERATOR"));
  }

  function renderPresets() {
    $("#preset-count").textContent = `共 ${state.presets.length} 个`;
    $("#preset-grid").innerHTML = state.presets.map((preset) => `
      <button class="preset ${preset.id === state.presetId ? "active" : ""}" type="button" data-preset="${esc(preset.id)}" aria-pressed="${preset.id === state.presetId ? "true" : "false"}">
        <span class="p-label">${esc(preset.label)}</span>
        <span class="p-model">${esc(modelLabel(preset.model))}</span>
        <span class="p-desc">${esc(preset.description || "")}</span>
      </button>`).join("");
  }

  const TOPO_LIBRARY_KEY = "aquapilot.topologies.v1";

  function readTopologyLibrary() {
    try {
      const parsed = JSON.parse(localStorage.getItem(TOPO_LIBRARY_KEY) || "[]");
      return Array.isArray(parsed) ? parsed.filter((item) => item && item.name && item.config) : [];
    } catch (_) { return []; }
  }

  function persistTopologyLibrary() {
    try { localStorage.setItem(TOPO_LIBRARY_KEY, JSON.stringify(state.topologies)); return true; }
    catch (error) { toast(`本机保存失败：${error.message}`, "error"); return false; }
  }

  function renderTopologyLibrary() {
    const box = $("#topo-library");
    if (!box) return;
    $("#topo-lib-count").textContent = state.topologies.length ? `${state.topologies.length} saved` : "LOCAL";
    if (!state.topologies.length) {
      box.innerHTML = `<div class="empty">还没有保存的拓扑</div>`;
      return;
    }
    box.innerHTML = state.topologies.map((item) => `
      <div class="topo-lib-item">
        <button class="topo-lib-load" data-topo-load="${esc(item.id)}" title="载入 ${esc(item.name)}" aria-label="载入本机拓扑：${esc(item.name)}">
          <strong>${esc(item.name)}</strong>
          <span>${item.units || 0} 节点 · ${item.connections || 0} 连接 · ${esc(String(item.savedAt || "").slice(0, 10))}</span>
        </button>
        <button class="topo-lib-del" data-topo-del="${esc(item.id)}" title="删除 ${esc(item.name)}" aria-label="删除本机拓扑：${esc(item.name)}">×</button>
      </div>`).join("");
  }

  async function saveCurrentTopology() {
    const topology = getTopology();
    if (!topology) { toast("只有 ASM1 自由拓扑可以保存；先切换到一个 ASM1 预设。", "warn"); return; }
    const localErrors = topologyLocalErrors(topology);
    if (localErrors.length) { toast(`拓扑还不能保存：${localErrors[0]}`, "error"); return; }
    const presetLabel = state.presets.find((item) => item.id === state.presetId)?.label;
    const name = ($("#topo-name").value || "").trim() || (presetLabel ? `${presetLabel} · 自定义` : topology.name) || `拓扑-${nowName()}`;
    try {
      const result = await api("/api/v1/topologies/validate", {method: "POST", body: JSON.stringify({...topology, name})});
      topology.name = name;
      const saved = {
        id: `local-${Date.now()}`,
        name,
        config: clone(topology),
        units: result.units,
        connections: result.connections,
        savedAt: new Date().toISOString(),
      };
      state.topologies = [saved, ...state.topologies.filter((item) => item.name !== name)].slice(0, 12);
      if (!persistTopologyLibrary()) return;
      renderTopologyLibrary();
      $("#topo-name").value = "";
      renderFlow();
      toast(`已保存到本机：${name}（${result.units} 节点 / ${result.connections} 连接）`);
    } catch (error) { toast(`保存失败：${error.message}`, "error"); }
  }

  function loadSavedTopology(id) {
    const item = state.topologies.find((entry) => entry.id === id);
    if (!item) return;
    state.presetId = null;
    state.model = "asm1";
    state.config = clone(item.config);
    state.name = `${item.name} · ${nowName()}`;
    state.durationMin = 1440;
    state.dtMin = 1;
    state.sampleEveryMin = 60;
    state.selected = {type: "unit", id: state.config.units?.[0]?.id || ""};
    state.exp = null;
    state.samples = [];
    state.topologyHistory = [];
    state.topologyFuture = [];
    state.detailSeq += 1;
    if (state.source) { state.source.close(); state.source = null; }
    validate();
    renderPresets();
    renderRun();
    renderScenarios();
    renderFlow();
    renderInspector();
    renderTelemetry();
    toast(`已载入本机拓扑：${item.name}`);
  }

  function deleteSavedTopology(id) {
    const item = state.topologies.find((entry) => entry.id === id);
    if (!item || !window.confirm(`删除本机拓扑“${item.name}”？`)) return;
    state.topologies = state.topologies.filter((entry) => entry.id !== id);
    if (!persistTopologyLibrary()) return;
    renderTopologyLibrary();
    toast(`已删除：${item.name}`);
  }

  function applyTopologyScenario(id) {
    const topology = getTopology();
    if (!topology) return;
    if (id === "reset") { loadPreset(state.presetId || state.defaultPreset); return; }
    pushTopologyHistory();
    if (id === "storm15") {
      const influent = topology.units.find((unit) => topologyType(unit) === "influent");
      if (influent) influent.flow_m3_h = num(influent.flow_m3_h, 0) * 1.5;
      topology.connections.forEach((edge) => { edge.flow_m3_h = num(edge.flow_m3_h, 0) * 1.5; });
      toast("已把进水和所有连接流量放大 1.5×，节点流平衡保持。");
    } else if (id === "lowdo") {
      topology.units.filter((unit) => topologyType(unit) === "aerobic").forEach((unit) => {
        unit.kla_h = 120;
        unit.do_setpoint = 1;
      });
      toast("所有好氧池 KLa=120、DO 设定=1.0。");
    } else if (id === "winter") {
      topology.units.forEach((unit) => {
        if (topologyType(unit) === "influent" && unit.water) unit.water.temperature_c = 12;
        if (["aerobic","anoxic","anaerobic"].includes(topologyType(unit)) && unit.initial) unit.initial.temperature_c = 12;
      });
      toast("进水与反应器初始温度改为 12°C。");
    }
    validate(); renderFlow(); renderInspector();
  }

  function scenarioNumber(selector, label, min, max) {
    const raw = $(selector).value.trim();
    if (!raw) return { ok: true, value: null };
    const value = Number(raw);
    if (!Number.isFinite(value) || value < min || value > max) {
      toast(`${label}需在 ${min}–${max} 之间。`, "warn");
      return { ok: false, value: null };
    }
    return { ok: true, value };
  }

  function customScenarioValues() {
    const flow = scenarioNumber("#cs-flow", "流量倍率", 0.2, 5);
    const doSet = scenarioNumber("#cs-do", "DO 设定", 0, 10);
    const kla = scenarioNumber("#cs-kla", "KLa", 0, 600);
    const temp = scenarioNumber("#cs-temp", "温度", 1, 40);
    if (![flow, doSet, kla, temp].every((entry) => entry.ok)) return null;
    if ([flow, doSet, kla, temp].every((entry) => entry.value === null)) {
      toast("至少填一项自定义工况。", "warn");
      return null;
    }
    return {flow, doSet, kla, temp};
  }

  function applyCustomScenario() {
    const values = customScenarioValues();
    if (!values) return;
    if (isVisualModel(state.model)) return applyPlantCustomScenario(values);
    const topology = getTopology();
    if (!topology) return;
    const {flow, doSet, kla, temp} = values;
    const aerobics = topology.units.filter((unit) => topologyType(unit) === "aerobic");
    if ((doSet.value !== null || kla.value !== null) && !aerobics.length) {
      toast("当前拓扑没有好氧池，无法应用 DO/KLa；请先加好氧池。", "warn");
      return;
    }
    const influent = topology.units.find((unit) => topologyType(unit) === "influent");
    if (flow.value !== null && !influent) {
      toast("当前拓扑没有进水节点，无法应用流量倍率。", "warn");
      return;
    }
    pushTopologyHistory();
    const notes = [];
    if (flow.value !== null) {
      influent.flow_m3_h = num(influent.flow_m3_h, 0) * flow.value;
      topology.connections.forEach((edge) => { edge.flow_m3_h = num(edge.flow_m3_h, 0) * flow.value; });
      notes.push(`流量 ×${fmt(flow.value, 2)}`);
    }
    if (doSet.value !== null) {
      aerobics.forEach((unit) => { unit.do_setpoint = doSet.value; });
      notes.push(`DO ${fmt(doSet.value, 1)} mg/L`);
    }
    if (kla.value !== null) {
      aerobics.forEach((unit) => { unit.kla_h = kla.value; });
      notes.push(`KLa ${fmt(kla.value, 0)} 1/h`);
    }
    if (temp.value !== null) {
      if (influent?.water) influent.water.temperature_c = temp.value;
      topology.units.forEach((unit) => {
        if (["aerobic", "anoxic", "anaerobic"].includes(topologyType(unit)) && unit.initial) {
          unit.initial.temperature_c = temp.value;
        }
      });
      notes.push(`温度 ${fmt(temp.value, 0)}°C`);
    }
    validate(); renderFlow(); renderInspector();
    toast(`已应用自定义工况：${notes.join("，")}。连续应用会叠加，可用撤销恢复。`);
  }

  function applyPlantCustomScenario(values) {
    const plants = (isParallelModel(state.model) ? (getParallelTrains() || []) : [getPlant()]).filter(Boolean);
    if (!plants.length) return;
    const {flow, doSet, kla, temp} = values;
    const aerobics = plants.flatMap((plant) => (plant.reactors || []).filter((reactor) => reactor.kind === "aerobic"));
    if ((doSet.value !== null || kla.value !== null) && !aerobics.length) {
      toast("当前工艺链没有好氧池，无法应用 DO/KLa。", "warn");
      return;
    }
    if (flow.value !== null && plants.some((plant) => !plant.influent)) {
      toast("当前工艺链没有进水边界，无法应用流量倍率。", "warn");
      return;
    }
    pushTopologyHistory();
    const notes = [];
    if (flow.value !== null) {
      plants.forEach((plant) => {
        plant.influent.flow_m3_h = num(plant.influent.flow_m3_h, 0) * flow.value;
        (plant.internal_recycles || []).forEach((item) => { item.flow_m3_h = num(item.flow_m3_h, 0) * flow.value; });
        if (plant.clarifier) {
          plant.clarifier.ras_flow_m3_h = num(plant.clarifier.ras_flow_m3_h, 0) * flow.value;
          plant.clarifier.was_flow_m3_h = num(plant.clarifier.was_flow_m3_h, 0) * flow.value;
        }
      });
      notes.push(`流量 ×${fmt(flow.value, 2)}（含内回流/RAS/WAS）`);
    }
    if (doSet.value !== null) {
      aerobics.forEach((reactor) => { reactor.do_setpoint = doSet.value; });
      notes.push(`DO ${fmt(doSet.value, 1)} mg/L`);
    }
    if (kla.value !== null) {
      aerobics.forEach((reactor) => { reactor.kla_h = kla.value; });
      notes.push(`KLa ${fmt(kla.value, 0)} 1/h`);
    }
    if (temp.value !== null) {
      plants.forEach((plant) => (plant.reactors || []).forEach((reactor) => { reactor.temperature_c = temp.value; }));
      notes.push(`温度 ${fmt(temp.value, 0)}°C`);
    }
    validate(); renderFlow(); renderInspector(); updateTopologyHistoryButtons();
    toast(`已应用自定义工况：${notes.join("，")}。连续应用会叠加，可用撤销恢复。`);
  }

  function customScenarioHtml(mode) {
    const topology = mode === "topology";
    return `<div class="custom-scenario">
          <div class="cs-head"><b>自定义工况</b><span>${topology ? "叠加当前画布" : "叠加当前工艺链"}</span></div>
          <div class="cs-grid">
            <div class="cs-field"><label for="cs-flow">流量倍率 ×（0.2–5）</label><input id="cs-flow" type="number" min="0.2" max="5" step="0.1" placeholder="留空跳过"></div>
            <div class="cs-field"><label for="cs-do">好氧 DO mg/L（0–10）</label><input id="cs-do" type="number" min="0" max="10" step="0.1" placeholder="留空跳过"></div>
            <div class="cs-field"><label for="cs-kla">好氧 KLa 1/h（0–600）</label><input id="cs-kla" type="number" min="0" max="600" step="1" placeholder="留空跳过"></div>
            <div class="cs-field"><label for="cs-temp">${topology ? "进水/池温" : "反应器温度"} °C（1–40）</label><input id="cs-temp" type="number" min="1" max="40" step="1" placeholder="留空跳过"></div>
          </div>
          <div class="cs-actions">
            <button class="btn primary" id="cs-apply">应用自定义</button>
            <button class="btn" id="cs-clear">清空</button>
            ${topology ? "" : '<button class="btn ghost" id="cs-undo" title="撤销上一步配置编辑">↶</button><button class="btn ghost" id="cs-redo" title="重做">↷</button>'}
          </div>
          <div class="cs-preview" id="cs-preview">尚未填值；空字段全部跳过。</div>
          <div class="hint">${topology ? "流量倍率只乘进水和所有连接，节点流平衡不变；DO/KLa 只改好氧池；温度同时改进水与反应器初始温度。空字段跳过。" : "流量倍率同时乘进水、内回流、RAS 与 WAS，保持整厂流量比例；DO/KLa 只改好氧池；温度改所有反应器。空字段跳过。示例：流量 1.5、DO 3、KLa 120、温度 12。"}</div>
        </div>`;
  }

  function updateCustomPreview() {
    const preview = $("#cs-preview");
    if (!preview) return;
    const items = [];
    const add = (selector, label, suffix = "") => {
      const raw = $(selector)?.value?.trim();
      if (!raw) return;
      const value = Number(raw);
      if (!Number.isFinite(value)) { items.push(`${label} 非法`); return; }
      items.push(`${label} ${fmt(value, value < 10 ? 2 : 0)}${suffix}`);
    };
    add("#cs-flow", "流量 ×");
    add("#cs-do", "DO", " mg/L");
    add("#cs-kla", "KLa", " 1/h");
    add("#cs-temp", "温度", "°C");
    preview.textContent = items.length ? `将应用：${items.join("，")}；空字段跳过。` : "尚未填值；空字段全部跳过。";
  }

  function bindCustomScenario(mode) {
    $("#cs-apply").addEventListener("click", applyCustomScenario);
    ["#cs-flow", "#cs-do", "#cs-kla", "#cs-temp"].forEach((selector) => $(selector)?.addEventListener("input", updateCustomPreview));
    updateCustomPreview();
    $("#cs-clear").addEventListener("click", () => {
      ["#cs-flow", "#cs-do", "#cs-kla", "#cs-temp"].forEach((selector) => { $(selector).value = ""; });
      updateCustomPreview();
    });
    if (mode !== "topology") {
      $("#cs-undo").addEventListener("click", undoTopology);
      $("#cs-redo").addEventListener("click", redoTopology);
      updateTopologyHistoryButtons();
    }
  }

  function renderScenarios() {
    if (isTopologyModel(state.model)) {
      const chips = [
        ["storm15", "高流量 ×1.5", "warn"],
        ["lowdo", "低 DO 胁迫", "warn"],
        ["winter", "冬季 12°C", "warn"],
        ["reset", "回到预设", ""],
      ];
      $("#scenario-grid").innerHTML = chips.map(([id, label, tone]) => `<button class="chip ${tone}" data-topo-scenario="${id}">${esc(label)}</button>`).join("") +
        `<div class="hint" style="grid-column:1/-1;line-height:1.6">高流量会把进水和所有连接流量同乘 1.5，保持节点流平衡；低 DO 只改好氧池 KLa/DO；冬季只改温度。自由拓扑的增删节点和连接在画布工具栏。</div>` +
        customScenarioHtml("topology");
      $$("#scenario-grid .chip").forEach((button) => button.addEventListener("click", () => applyTopologyScenario(button.dataset.topoScenario)));
      bindCustomScenario("topology");
      return;
    }
    if (isVisualModel(state.model)) {
      $("#scenario-grid").innerHTML = SCENARIOS.map((scenario) => `<button class="chip ${scenario.tone}" data-scenario="${scenario.id}">${esc(scenario.label)}</button>`).join("") +
        `<div class="hint" style="grid-column:1/-1;line-height:1.6">固定工况只改当前 A2O 工艺链；自定义工况可以一次叠加流量、DO/KLa 与温度。</div>` +
        customScenarioHtml("plant");
      $$("#scenario-grid .chip").forEach((button) => button.addEventListener("click", () => {
        const scenario = SCENARIOS.find((s) => s.id === button.dataset.scenario);
        if (!scenario) return;
        if (scenario.id === "reset") { scenario.apply(); return; }
        const targets = isParallelModel(state.model) ? (getParallelTrains() || []) : [getPlant()].filter(Boolean);
        if (!targets.length) { toast("当前模型没有可视化工艺链，请用高级 JSON 改配置。", "warn"); return; }
        targets.forEach((plant) => scenario.apply(plant));
        validate(); renderFlow(); renderInspector(); toast(`已注入：${scenario.label}`);
      }));
      bindCustomScenario("plant");
      return;
    }
    $("#scenario-grid").innerHTML = SCENARIOS.map((scenario) => `<button class="chip ${scenario.tone}" data-scenario="${scenario.id}">${esc(scenario.label)}</button>`).join("");
    $$("#scenario-grid .chip").forEach((button) => button.addEventListener("click", () => {
      const scenario = SCENARIOS.find((s) => s.id === button.dataset.scenario);
      if (!scenario) return;
      if (scenario.id === "reset") { scenario.apply(); return; }
      if (!isVisualModel(state.model) || !getPlant()) { toast("当前模型没有可视化工艺链，请用高级 JSON 改配置。", "warn"); return; }
      scenario.apply(getPlant());
      validate(); renderFlow(); renderInspector(); toast(`已注入：${scenario.label}`);
    }));
  }

  function renderRun() {
    $("#exp-name").value = state.name;
    $("#model").value = state.model;
    const days = isDaysModel(state.model);
    $("#duration-label").textContent = days ? "模拟时长（天）" : "模拟时长（分钟）";
    $("#duration").value = days ? fmt(state.durationMin / 1440, 2) : state.durationMin;
    $("#duration").step = days ? "0.1" : "1";
    $("#duration").min = days ? "0.01" : "1";
    $("#duration").max = days ? "365" : "525600";
    $("#duration-hint").textContent = durationHint();
    $("#dt-label").textContent = days ? "泥线步长（天）" : "步长（分钟）";
    $("#dt").value = days ? state.sludgeDtDays : state.dtMin;
    $("#dt").step = "any";
    $("#dt").min = days ? "0.000001" : "0.000001";
    $("#dt").max = days ? "" : "1";
    $("#sample-every").value = state.sampleEveryMin;
    $("#sludge-days-wrap").classList.toggle("hidden", state.model !== "asm2d-adm1-loop");
    $("#sludge-days").value = state.sludgeDays;
    const topologyMode = isTopologyModel(state.model);
    $("#topo-save").disabled = !topologyMode;
    $("#topo-name").disabled = !topologyMode;
    $("#model-hint").textContent = days
      ? "ADM1 / 泥线用天为单位；模型只输出最终状态一行。"
      : isParallelModel(state.model)
        ? "ASM2d 多系列：在「工艺编排」里切换系列，每个系列独立编辑池体/二沉池；结果为各系列按总流量汇总。"
        : state.model === "asm2d-adm1-loop"
        ? "在「工艺编排」里编辑 A2O 池体；泥线使用默认 Asm2dSludgeConfig（可在高级 JSON 里加 sludge）。"
        : isTopologyModel(state.model)
          ? "ASM1 自由拓扑：在「工艺编排」里增删节点和连接；每条连接流量必须显式，服务端会编译并检查流平衡。"
          : "ASM2d 整厂：在「工艺编排」里编辑池型、池容、DO、回流与二沉池；不改就用预设直接跑。";
    renderStageTag();
  }

  function renderStageTag() {
    const trains = getParallelTrains();
    $("#stage-tag").textContent = `${modelLabel(state.model)}${trains?.length ? ` · ${trains.length} 系列` : ""}`;
  }

  function flowTerminal(title, subtitle, tone = "") {
    return `<div class="terminal ${tone}"><div class="t-icon"><svg viewBox="0 0 24 24" width="15" height="15" fill="currentColor"><path d="M12 3c-.4 0-.7.2-.9.5C9.5 6 5 10.7 5 14.3c0 3.2 2.6 5.7 7 5.7s7-2.5 7-5.7C19 10.7 14.5 6 12.9 3.5c-.2-.3-.5-.5-.9-.5Z"/></svg></div><strong>${esc(title)}</strong><small>${subtitle}</small></div>`;
  }

  function flowArrow() {
    return `<div class="flow-arrow"><svg viewBox="0 0 24 12"><path d="M2 6h17M15 1l5 5-5 5" fill="none" stroke="currentColor" stroke-width="1.3"/></svg></div>`;
  }

  function renderSpecialFlow() {
    const flow = $("#flow");
    const config = state.config || {};
    const model = state.model;
    $("#recycle-strip").innerHTML = "";
    let html = "";
    if (model === "adm1") {
      const feedFlow = num(config.flow_m3_per_d, 0) / 24;
      const volume = num(config.volume_m3, 0);
      const hrt = feedFlow > 0 ? volume / (config.flow_m3_per_d || 1) : 0;
      html += flowTerminal("进料", `${fmt(feedFlow, 1)} m³/h<br><span class="faint">${fmt(config.flow_m3_per_d, 0)} m³/d</span>`) + flowArrow();
      html += `<article class="reactor-node special"><div class="n-top"><span class="seq">01</span><span class="kind anaerobic">CSTR</span></div><h3>ADM1 消化器</h3><div class="n-meta">${fmt(volume, 0)} m³ · ${fmt(config.temperature_k, 1)} K</div><div class="vol-track"><i style="width:100%"></i></div><div class="n-foot"><span>HRT ${fmt(hrt, 1)} d</span><span>气液比 ${fmt(config.gas_volume_ratio, 2)}</span></div></article>` + flowArrow();
      html += flowTerminal("消化液", "COD / N / pH 由 ADM1 状态输出", "out") + flowArrow();
      html += flowTerminal("沼气", "CH₄ / CO₂ / H₂ 准稳态", "out");
    } else {
      const feedFlow = num(config.feed?.flow_m3_per_d, 0) / 24;
      html += flowTerminal("污泥进料", `${fmt(feedFlow, 1)} m³/h<br><span class="faint">${fmt(config.feed?.flow_m3_per_d, 0)} m³/d</span>`) + flowArrow();
      html += `<article class="reactor-node special"><div class="n-top"><span class="seq">01</span><span class="kind anoxic">THICKENER</span></div><h3>重力浓缩</h3><div class="n-meta">底流 ${fmt(num(config.thickener?.underflow_fraction, 0) * 100, 0)}% · 捕集 ${fmt(num(config.thickener?.solids_capture, 0) * 100, 0)}%</div><div class="vol-track"><i style="width:${Math.max(6, Math.min(100, num(config.thickener?.solids_capture, 0) * 100))}%"></i></div><div class="n-foot"><span>溢流回进水</span><span>P 示踪</span></div></article>` + flowArrow();
      html += `<article class="reactor-node special"><div class="n-top"><span class="seq">02</span><span class="kind anaerobic">ADM1</span></div><h3>厌氧消化</h3><div class="n-meta">${fmt(config.digester_volume_m3, 0)} m³ · ${fmt(config.temperature_k, 1)} K</div><div class="vol-track"><i style="width:100%"></i></div><div class="n-foot"><span>沼气 ${fmt(config.gas_volume_ratio, 2)}</span><span>准稳态</span></div></article>` + flowArrow();
      html += `<article class="reactor-node special"><div class="n-top"><span class="seq">03</span><span class="kind aerobic">DEWATER</span></div><h3>机械脱水</h3><div class="n-meta">泥饼 ${fmt(config.dewatering?.cake_ts_kg_per_m3, 1)} kg/m³</div><div class="vol-track"><i style="width:${Math.max(6, Math.min(100, num(config.dewatering?.solids_capture, 0) * 100))}%"></i></div><div class="n-foot"><span>捕集 ${fmt(num(config.dewatering?.solids_capture, 0) * 100, 0)}%</span><span>滤液回流</span></div></article>` + flowArrow();
      html += flowTerminal("泥饼", "外运边界", "out") + flowArrow() + flowTerminal("滤液", "回流 A2O 进水", "out");
    }
    flow.innerHTML = html;
  }

  function renderTrainNetwork() {
    const wrap = $("#train-network");
    const trains = getParallelTrains();
    if (!wrap || !isParallelModel(state.model) || !trains || trains.length < 2) {
      if (wrap) wrap.className = "train-network hidden";
      return;
    }
    const total = trains.reduce((sum, plant) => sum + num(plant.influent?.flow_m3_h, 0), 0);
    const branches = trains.map((plant, index) => {
      const reactors = (plant.reactors || []).map((reactor) => `<span class="tn-pill ${esc(reactor.kind || "aerobic")}">${esc(reactor.name || reactor.id || "池")}</span>`).join('<span class="tn-arrow">→</span>');
      return `<div class="tn-branch"><div class="tn-branch-head"><b>${trainLabel(index)}</b><small>${fmt(plant.influent?.flow_m3_h, 0)} m³/h · ${plant.reactors?.length || 0} 池</small></div><div class="tn-chain">${reactors}<span class="tn-arrow">→</span><span class="tn-pill clarifier">二沉池</span><span class="tn-arrow">→</span><span class="tn-pill clarifier">出水</span></div></div>`;
    }).join("");
    wrap.className = "train-network";
    wrap.innerHTML = `<div class="tn-split"><b>进水汇流</b><small>${fmt(total, 0)} m³/h<br>分流到 ${trains.length} 条系列</small></div><div class="tn-branches">${branches}</div><div class="tn-merge"><b>出水汇总</b><small>按流量加权<br>进入结果页</small></div>`;
  }

  function renderTrainTabs() {
    const wrap = $("#train-tabs");
    if (!wrap) return;
    const trains = getParallelTrains();
    if (!trains || !trains.length) {
      wrap.classList.add("hidden");
      wrap.innerHTML = "";
      return;
    }
    wrap.classList.remove("hidden");
    const total = trains.reduce((sum, plant) => sum + num(plant.influent?.flow_m3_h, 0), 0);
    wrap.innerHTML = trains.map((plant, index) => `
      <button class="train-tab ${index === state.train ? "active" : ""}" data-train="${index}">
        <b>${trainLabel(index)} · ${esc(plant.name || plant.id || `系列 ${index + 1}`)}</b>
        <span>${fmt(plant.influent?.flow_m3_h, 0)} m³/h · ${plant.reactors?.length || 0} 池</span>
      </button>`).join("") +
      `<span class="train-total">总进水 ${fmt(total, 0)} m³/h · ${trains.length} 系列</span>`;
    $$("#train-tabs .train-tab").forEach((tab) => tab.addEventListener("click", () => {
      const index = Number(tab.dataset.train);
      if (!Number.isInteger(index) || index === state.train) return;
      state.train = index;
      state.selected = {type: "reactor", index: 0};
      renderFlow(); renderInspector();
    }));
  }

  let flowHintRaf = 0;
  function measureFlowScrollHint(scroller, hint) {
    const overflow = scroller.clientWidth > 0 && scroller.scrollWidth > scroller.clientWidth + 4;
    hint.classList.toggle("hidden", !overflow);
    if (overflow) {
      const atEnd = scroller.scrollLeft + scroller.clientWidth >= scroller.scrollWidth - 4;
      hint.textContent = atEnd ? "← 横向滚动返回" : "← 横向滚动查看全部单元 →";
    }
  }
  function updateFlowScrollHint() {
    const scroller = document.querySelector(".flow-scroll");
    const hint = $("#flow-scroll-hint");
    if (!scroller || !hint) return;
    // Measure immediately when the topology panel is visible; rAF is only a
    // fallback for hidden panels (mobile software WebGL can starve frames).
    if (scroller.clientWidth > 0) {
      if (flowHintRaf) { cancelAnimationFrame(flowHintRaf); flowHintRaf = 0; }
      measureFlowScrollHint(scroller, hint);
      return;
    }
    if (flowHintRaf) cancelAnimationFrame(flowHintRaf);
    flowHintRaf = requestAnimationFrame(() => { flowHintRaf = 0; measureFlowScrollHint(scroller, hint); });
  }

  function renderFlow() {
    renderTrainTabs();
    renderTrainNetwork();
    const flow = $("#flow");
    flow.className = "flow";
    const specialModel = state.model === "adm1" || state.model === "sludge-line";
    $("#crumb-model").textContent = isTopologyModel(state.model) ? "ASM1 · 自由拓扑" : isParallelModel(state.model) ? "ASM2d · 多系列" : isVisualModel(state.model) ? "ASM2d · 整厂" : specialModel ? (state.model === "adm1" ? "ADM1 · 消化器" : "泥线 · 浓缩+消化+脱水") : "模型配置";
    $("#stage-eyebrow").textContent = isTopologyModel(state.model) ? "PROCESS TOPOLOGY / FREEFORM" : isParallelModel(state.model) ? "PROCESS TOPOLOGY / MULTI-TRAIN" : specialModel ? (state.model === "adm1" ? "PROCESS / ADM1 CSTR" : "PROCESS / SLUDGE LINE") : "PROCESS TOPOLOGY / A2O";
    $("#stage-sub").textContent = isTopologyModel(state.model)
      ? "节点和连接都由你决定：工具栏加节点，连接表加边；选中节点在下方改池型、池容、DO 与进水组分。"
      : isParallelModel(state.model)
        ? "多系列并列：上方切换系列，每个系列独立编辑池体、回流与二沉池；结果按总流量汇总。"
        : specialModel
          ? "只读工艺摘要：体积、流量、温度与沼气/泥饼边界一眼可见；详细参数在高级 JSON 中编辑。"
          : "拖拽池体改串联顺序，点选节点在下方改参数；内回流、RAS/WAS、PAC 与三级过滤都在同一条流程上可见。";
    $(".stage-foot .legend").innerHTML = isTopologyModel(state.model)
      ? `<span><i class="swatch"></i>过程边</span><span><i class="swatch amber"></i>回流边</span><span><i class="swatch red"></i>边界/废弃</span>`
      : specialModel
        ? `<span><i class="swatch"></i>物料流</span><span><i class="swatch amber"></i>沼气 / 回流</span><span><i class="swatch red"></i>泥饼 / 滤液</span>`
        : `<span><i class="swatch"></i>厌氧 / 好氧</span><span><i class="swatch amber"></i>缺氧 / 回流</span><span><i class="swatch red"></i>限制 / 旁路</span>`;
    if (specialModel) { renderSpecialFlow(); renderStageChips(); updateFlowScrollHint(); return; }
    if (isTopologyModel(state.model)) { renderTopologyFlow(); renderStageChips(); updateFlowScrollHint(); return; }
    const plant = getPlant();
    if (!isVisualModel(state.model) || !plant) {
      flow.innerHTML = `<div class="empty-visual" style="min-width:680px"><strong>该模型没有 A2O 可视化链</strong>当前模型使用 JSON 配置；点“高级 JSON”查看或修改。ASM1 / ADM1 / 泥线仍可从左侧预设一键运行。</div>`;
      $("#recycle-strip").innerHTML = "";
      renderStageChips();
      updateFlowScrollHint();
      return;
    }
    const reactors = plant.reactors || [];
    const maxVol = Math.max(1, ...reactors.map((r) => num(r.volume_m3, 0)));
    const feed = plant.influent || {};
    let html = `
      <div class="terminal ${state.selected.type === "influent" ? "selected" : ""}" data-select="influent" title="点击编辑进水">
        <div class="t-icon"><svg viewBox="0 0 24 24" width="15" height="15" fill="currentColor"><path d="M12 3c-.4 0-.7.2-.9.5C9.5 6 5 10.7 5 14.3c0 3.2 2.6 5.7 7 5.7s7-2.5 7-5.7C19 10.7 14.5 6 12.9 3.5c-.2-.3-.5-.5-.9-.5Zm0 15.1c-2.2 0-3.8-1.7-3.8-3.8 0-1.8 1.4-3.9 3.8-6.6 2.4 2.7 3.8 4.8 3.8 6.6 0 2.1-1.6 3.8-3.8 3.8Z"/></svg></div>
        <strong>进水</strong><small>${fmt(feed.flow_m3_h, 0)} m³/h<br><span class="faint">NH₄ ${fmt(feed.state?.snh4)}</span></small>
      </div>
      <div class="flow-arrow"><svg viewBox="0 0 24 12"><path d="M2 6h17M15 1l5 5-5 5" fill="none" stroke="currentColor" stroke-width="1.3"/></svg></div>`;
    reactors.forEach((reactor, index) => {
      const kind = reactor.kind || "aerobic";
      const selected = state.selected.type === "reactor" && state.selected.index === index;
      const volPct = Math.max(6, Math.round(num(reactor.volume_m3, 0) / maxVol * 100));
      html += `
        <article class="reactor-node ${selected ? "selected" : ""}" data-reactor-index="${index}" draggable="true" title="拖拽改顺序">
          <div class="n-top"><span class="seq">${String(index + 1).padStart(2, "0")}</span><span class="kind ${kind}">${kind}</span></div>
          <h3>${esc(reactor.name || reactor.id || `反应器 ${index + 1}`)}</h3>
          <div class="n-meta">${fmt(reactor.volume_m3, 0)} m³ · ${fmt(reactor.temperature_c, 1)}°C</div>
          <div class="vol-track"><i style="width:${volPct}%"></i></div>
          <div class="n-foot"><span>KLa ${fmt(reactor.kla_h, 0)}</span><span>DO ${fmt(reactor.do_setpoint, 1)}</span></div>
        </article>
        <div class="flow-arrow"><svg viewBox="0 0 24 12"><path d="M2 6h17M15 1l5 5-5 5" fill="none" stroke="currentColor" stroke-width="1.3"/></svg></div>`;
    });
    html += `<button class="add-node" id="add-reactor-inline" title="新增一个反应器"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5"><path d="M12 5v14M5 12h14"/></svg>新增反应器</button>`;
    html += `<div class="flow-arrow"><svg viewBox="0 0 24 12"><path d="M2 6h17M15 1l5 5-5 5" fill="none" stroke="currentColor" stroke-width="1.3"/></svg></div>`;
    if (plant.clarifier) {
      const clarifier = plant.clarifier || {};
      const selected = state.selected.type === "clarifier";
      const layers = Math.max(2, Math.min(20, Math.round(num(clarifier.layers, 10))));
      const lines = Array.from({length: layers - 1}, (_, i) => `<span class="layer" style="bottom:${((i + 1) / layers) * 100}%"></span>`).join("");
      html += `
        <article class="clarifier-node ${selected ? "selected" : ""}" data-select="clarifier" title="点击编辑二沉池">
          <div class="c-head"><span class="c-kind">SETTLER</span><span class="seq">${String(reactors.length + 1).padStart(2, "0")}</span></div>
          <h3>${esc(clarifier.name || "二沉池")}</h3>
          <div class="tank"><div class="water"></div><div class="blanket"></div>${lines}<span class="ras">RAS ${fmt(clarifier.ras_flow_m3_h, 0)}</span></div>
          <div class="c-metrics"><span>A ${fmt(clarifier.area_m2, 0)} m²</span><span>WAS ${fmt(clarifier.was_flow_m3_h, 0)}</span></div>
        </article>
        <div class="flow-arrow"><svg viewBox="0 0 24 12"><path d="M2 6h17M15 1l5 5-5 5" fill="none" stroke="currentColor" stroke-width="1.3"/></svg></div>`;
    }
    html += `
      <div class="terminal out" data-select="effluent" title="最终出水">
        <div class="t-icon"><svg viewBox="0 0 24 24" width="15" height="15" fill="currentColor"><path d="M4 17h16v2H4zM7 7h2v8H7zM11 4h2v11h-2zM15 9h2v6h-2z"/></svg></div>
        <strong>出水</strong><small>${fmt(plant.effluent?.flow_m3_h ?? feed.flow_m3_h, 0)} m³/h<br><span class="faint">${plant.tertiary ? "三级过滤后" : "二沉池后"}</span></small>
      </div>`;
    flow.innerHTML = html;

    $$("[data-select]").forEach((node) => node.addEventListener("click", () => {
      const type = node.dataset.select;
      if (type === "influent") state.selected = {type: "influent"};
      else if (type === "clarifier") state.selected = {type: "clarifier"};
      else if (type === "effluent") state.selected = {type: "effluent"};
      renderFlow(); renderInspector();
    }));
    $$(".reactor-node").forEach((node) => {
      node.addEventListener("click", () => {
        state.selected = {type: "reactor", index: Number(node.dataset.reactorIndex)};
        renderFlow(); renderInspector();
      });
      node.addEventListener("dragstart", (event) => {
        event.dataTransfer.setData("text/plain", node.dataset.reactorIndex);
        node.classList.add("dragging");
      });
      node.addEventListener("dragend", () => node.classList.remove("dragging"));
      node.addEventListener("dragover", (event) => event.preventDefault());
      node.addEventListener("drop", (event) => {
        event.preventDefault();
        const from = Number(event.dataTransfer.getData("text/plain"));
        const to = Number(node.dataset.reactorIndex);
        if (Number.isInteger(from) && from !== to && from >= 0 && from < plant.reactors.length) {
          reorderReactors(from, to);
        }
      });
    });
    const inlineAdd = $("#add-reactor-inline");
    if (inlineAdd) inlineAdd.addEventListener("click", addReactor);

    const recycles = (plant.internal_recycles || []);
    const recycleHtml = recycles.length
      ? recycles.map((recycle, index) => `<button class="recycle-pill ${state.selected.type === "recycle" && state.selected.index === index ? "selected" : ""}" data-recycle-index="${index}"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6"><path d="M4 8h14a3 3 0 0 1 3 3v2M17 4l3 4-3 4M20 16H6a3 3 0 0 1-3-3v-2M7 20l-3-4 3-4"/></svg>内回流 ${fmt(recycle.flow_m3_h, 0)} m³/h · ${esc(reactorName(recycle.from))} → ${esc(reactorName(recycle.to))}</button>`).join("")
      : `<span class="faint" style="font-size:10px">未配置内回流</span>`;
    $("#recycle-strip").innerHTML = `${recycleHtml}<button class="recycle-add" id="add-recycle">+ 内回流</button>`;
    $$("#recycle-strip .recycle-pill").forEach((pill) => pill.addEventListener("click", () => {
      state.selected = {type: "recycle", index: Number(pill.dataset.recycleIndex)};
      renderFlow(); renderInspector();
    }));
    $("#add-recycle").addEventListener("click", addRecycle);
    renderStageChips();
    updateFlowScrollHint();
  }

  function topologyTypeLabel(type) {
    return ({influent: "进水", aerobic: "好氧", anoxic: "缺氧", anaerobic: "厌氧", clarifier: "二沉池", effluent: "出水", waste: "废弃"})[type] || type;
  }

  function topologyLayout(topology) {
    const levels = new Map(topology.units.map((unit) => [unit.id, 0]));
    const backEdge = (edge) => edge.recycle === "ras" || edge.recycle === "internal";
    // Longest-path layering over forward edges; back-edges are drawn separately.
    for (let pass = 0; pass < topology.units.length; pass++) {
      topology.connections.forEach((edge) => {
        if (backEdge(edge)) return;
        const from = levels.get(edge.from);
        const to = levels.get(edge.to);
        if (from === undefined || to === undefined) return;
        if (to < from + 1) levels.set(edge.to, from + 1);
      });
    }
    const groups = new Map();
    topology.units.forEach((unit) => {
      const level = levels.get(unit.id) || 0;
      if (!groups.has(level)) groups.set(level, []);
      groups.get(level).push(unit);
    });
    const positions = {};
    let maxLevel = 0;
    let maxRows = 1;
    groups.forEach((units, level) => {
      maxLevel = Math.max(maxLevel, level);
      maxRows = Math.max(maxRows, units.length);
      units.forEach((unit, row) => {
        positions[unit.id] = {x: 28 + level * 190, y: 18 + row * 108};
      });
    });
    return {
      positions,
      width: Math.max(980, 28 + (maxLevel + 1) * 190 + 148),
      height: Math.max(470, 18 + maxRows * 108 + 56),
    };
  }

  function topologyEdgePath(from, to, recycle) {
    const x1 = from.x + 148;
    const y1 = from.y + 44;
    const x2 = to.x;
    const y2 = to.y + 44;
    if (recycle || x2 <= x1) {
      return `M${x1},${y1} C${x1 + 58},${y1 + 92} ${x2 - 58},${y2 + 92} ${x2},${y2}`;
    }
    return `M${x1},${y1} C${x1 + 58},${y1} ${x2 - 58},${y2} ${x2},${y2}`;
  }

  function topologyNodeSummary(unit) {
    const type = topologyType(unit);
    if (type === "influent") return `${fmt(unit.flow_m3_h, 0)} m³/h · COD ${fmt(unit.water?.cod, 0)}`;
    if (type === "effluent") return "最终出水边界";
    if (type === "clarifier") return `A ${fmt(unit.area_m2, 0)} m² · ${fmt(unit.depth_m, 1)} m`;
    if (type === "waste") return "WAS / 废弃边界";
    if (unit.initial) return `${fmt(unit.volume_m3, 0)} m³ · MLSS ${fmt(unit.initial.mlss, 0)}`;
    return `${fmt(unit.volume_m3, 0)} m³`;
  }

  function topologyConnectHtml(topology) {
    const unitOptions = topology.units.map((unit) => [unit.id, `${unit.name || unit.id} · ${topologyTypeLabel(topologyType(unit))}`]);
    const selected = topologySelectedUnit();
    const fromDefault = selected && topologyType(selected) !== "effluent" ? selected.id : topology.units[0]?.id;
    const toDefault = topology.units.find((unit) => unit.id !== fromDefault && topologyType(unit) !== "influent")?.id || topology.units[0]?.id;
    return `
      <div class="topo-inspector-connect">
        <h3>新增连接</h3>
        <div class="connect-row">
          <div class="field"><label>从</label><select class="control" id="topo-edge-from">${unitOptions.map(([id, label]) => `<option value="${esc(id)}" ${id === fromDefault ? "selected" : ""}>${esc(label)}</option>`).join("")}</select></div>
          <div class="field"><label>到</label><select class="control" id="topo-edge-to">${unitOptions.map(([id, label]) => `<option value="${esc(id)}" ${id === toDefault ? "selected" : ""}>${esc(label)}</option>`).join("")}</select></div>
          <div class="field"><label>流量 m³/h</label><input class="control mono" id="topo-edge-flow" type="number" min="1" step="1" value="1000"></div>
          <div class="field"><label>边类型</label><select class="control" id="topo-edge-recycle"><option value="none">普通过程边</option><option value="internal">内回流</option><option value="ras">RAS</option><option value="was">WAS</option></select></div>
        </div>
        <button class="btn" data-action="add-topology-edge">加入连接</button>
        <p class="hint">流量必须显式；回流边（内回流/RAS）会作为 back-edge，不参与前向拓扑排序。</p>
      </div>`;
  }

  function renderTopologyFlow() {
    const flow = $("#flow");
    const topology = getTopology();
    flow.className = "flow topology-mode";
    if (!topology || !Array.isArray(topology.units) || !topology.units.length) {
      flow.innerHTML = `<div class="empty-visual"><strong>还没有拓扑节点</strong>从左侧选择一个 ASM1 预设，或用“+ 反应器”开始。</div>`;
      $("#recycle-strip").innerHTML = "";
      return;
    }
    const layout = topologyLayout(topology);
    const selectedUnit = state.selected.type === "unit" ? state.selected.id : null;
    const selectedEdge = state.selected.type === "edge" ? state.selected.id : null;
    const toolbar = `
      <div class="topo-toolbar">
        <span class="toolbar-label">FREEFORM TOPOLOGY</span>
        <button class="chip" data-topo-add="aerobic">+ 好氧池</button>
        <button class="chip" data-topo-add="anoxic">+ 缺氧池</button>
        <button class="chip" data-topo-add="anaerobic">+ 厌氧池</button>
        <button class="chip" data-topo-add="clarifier">+ 二沉池</button>
        <button class="chip" data-topo-add="effluent">+ 出水</button>
        <button class="chip" id="topo-relayout">重新布局</button>
        <button class="chip" id="topo-undo" title="撤销上一步结构编辑">↶ 撤销</button>
        <button class="chip" id="topo-redo" title="重做">↷ 重做</button>
        <span class="faint" style="font-size:9px">节点自动排布；连线由连接表决定</span>
      </div>`;
    const svg = `<svg class="topo-svg" viewBox="0 0 ${layout.width} ${layout.height}" width="${layout.width}" height="${layout.height}" aria-label="ASM1 自由拓扑连线">
      <defs>
        <marker id="topo-arrow" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="7" markerHeight="7" orient="auto"><path d="M0,0 L8,4 L0,8 z" fill="#8fb9aa"/></marker>
        <marker id="topo-arrow-recycle" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="7" markerHeight="7" orient="auto"><path d="M0,0 L8,4 L0,8 z" fill="#c58a2a"/></marker>
      </defs>
      ${topology.connections.map((edge) => {
        const from = layout.positions[edge.from];
        const to = layout.positions[edge.to];
        if (!from || !to) return "";
        const recycle = edge.recycle === "ras" || edge.recycle === "internal";
        const d = topologyEdgePath(from, to, recycle);
        const labelX = (from.x + 148 + to.x) / 2;
        const labelY = (from.y + to.y) / 2 + (recycle ? 102 : 12);
        return `<path class="topo-edge ${recycle ? "recycle" : ""}" d="${d}" marker-end="url(#${recycle ? "topo-arrow-recycle" : "topo-arrow"})" style="${edge.id === selectedEdge ? "stroke-width:2.4" : ""}"/>
          <path class="topo-edge-hit" data-edge-id="${esc(edge.id)}" d="${d}"/>
          <text class="topo-edge-label ${recycle ? "recycle" : ""}" data-edge-id="${esc(edge.id)}" x="${labelX}" y="${labelY}" text-anchor="middle">${fmt(edge.flow_m3_h, 0)}${recycle ? " · " + esc(edge.recycle.toUpperCase()) : ""}</text>`;
      }).join("")}
    </svg>`;
    const nodes = topology.units.map((unit) => {
      const pos = layout.positions[unit.id] || {x: 28, y: 18};
      const type = topologyType(unit);
      return `<article class="topo-unit ${esc(type)} ${selectedUnit === unit.id ? "selected" : ""}" style="left:${pos.x}px;top:${pos.y}px" data-unit-id="${esc(unit.id)}">
        <div class="u-head"><span class="u-type">${esc(topologyTypeLabel(type))}</span><span class="u-id">${esc(unit.id)}</span></div>
        <strong>${esc(unit.name || unit.id)}</strong>
        <small>${topologyNodeSummary(unit)}</small>
      </article>`;
    }).join("");
    flow.innerHTML = toolbar + `<div class="topology-canvas" style="width:${layout.width}px;height:${layout.height}px">${svg}${nodes}</div>`;
    $("#recycle-strip").innerHTML = `<span class="faint" style="font-size:9.5px">${topology.units.length} 节点 · ${topology.connections.length} 连接 · 选中节点或连线后在下方编辑</span>`;
    $$("[data-topo-add]").forEach((button) => button.addEventListener("click", () => addTopologyUnit(button.dataset.topoAdd)));
    $("#topo-relayout").addEventListener("click", () => { renderFlow(); toast("已按前向拓扑重新布局。"); });
    $("#topo-undo").addEventListener("click", undoTopology);
    $("#topo-redo").addEventListener("click", redoTopology);
    $$(".topo-unit").forEach((node) => node.addEventListener("click", () => {
      state.selected = {type: "unit", id: node.dataset.unitId};
      renderFlow(); renderInspector();
    }));
    $$(".topo-edge-hit").forEach((path) => path.addEventListener("click", (event) => {
      event.stopPropagation();
      state.selected = {type: "edge", id: path.dataset.edgeId};
      renderFlow(); renderInspector();
    }));
    updateTopologyHistoryButtons();
  }

  function renderTopologyInspector() {
    const inspector = $("#inspector");
    const topology = getTopology();
    if (!topology) {
      inspector.innerHTML = `<div class="inspector-empty">没有可编辑的 ASM1 拓扑。</div>`;
      return;
    }
    if (state.selected.type === "edge") {
      const edge = topology.connections.find((item) => item.id === state.selected.id);
      if (!edge && Array.isArray(topology.units) && topology.units.length) { state.selected = {type: "unit", id: topology.units[0].id}; return renderTopologyInspector(); }
      if (!edge) { inspector.innerHTML = `<div class="inspector-empty">当前连接不存在，且拓扑没有可编辑节点。</div>`; return; }
      inspector.innerHTML = `
        <div class="inspector-head"><div><h2>连接 ${esc(edge.id)}</h2><div class="sub">${esc(edge.from)} → ${esc(edge.to)}</div></div><span class="tag">EDGE</span></div>
        <div class="inspector-grid">
          ${field("流量 m³/h", "edge.flow_m3_h", edge.flow_m3_h, {min: "1"})}
          ${selectField("边类型", "edge.recycle", edge.recycle || "none", [["none","普通过程边"],["internal","内回流"],["ras","RAS"],["was","WAS"]])}
        </div>
        <div class="inspector-actions"><button class="btn" data-action="delete-topology-edge">删除连接</button></div>
        ${topologyConnectHtml(topology)}`;
      return;
    }
    const unit = topologySelectedUnit();
    if (!unit && Array.isArray(topology.units) && topology.units.length) { state.selected = {type: "unit", id: topology.units[0].id}; return renderTopologyInspector(); }
    if (!unit) { inspector.innerHTML = `<div class="inspector-empty">当前拓扑没有节点；用画布工具栏新增反应器，或从左侧选择 ASM1 预设恢复。</div>`; return; }
    const type = topologyType(unit);
    const initial = unit.initial || {};
    const water = unit.water || {};
    const typeEntries = [["aerobic","好氧"],["anoxic","缺氧"],["anaerobic","厌氧"]];
    let fields = field("名称", "unit.name", unit.name || unit.id, {type: "text", span: "span2"});
    if (type === "influent") {
      fields += field("流量 m³/h", "unit.flow_m3_h", unit.flow_m3_h, {min: "1"});
      fields += field("COD mg/L", "unit.water.cod", water.cod ?? 0, {min: "0"});
      fields += field("NH₄-N mg/L", "unit.water.nh4_n", water.nh4_n ?? 0, {min: "0"});
      fields += field("NO₃-N mg/L", "unit.water.no3_n", water.no3_n ?? 0, {min: "0"});
      fields += field("TP mg/L", "unit.water.tp", water.tp ?? 0, {min: "0"});
      fields += field("SS mg/L", "unit.water.ss", water.ss ?? 0, {min: "0"});
      fields += field("碱度 mg/L", "unit.water.alkalinity", water.alkalinity ?? 0, {min: "0"});
      fields += field("DO mg/L", "unit.water.dissolved_oxygen", water.dissolved_oxygen ?? 0, {min: "0"});
      fields += field("温度 °C", "unit.water.temperature_c", water.temperature_c ?? 20, {step: "0.1"});
    } else if (["aerobic","anoxic","anaerobic"].includes(type)) {
      fields += selectField("池型", "unit.type", type, typeEntries);
      fields += field("池容 m³", "unit.volume_m3", unit.volume_m3, {min: "1"});
      fields += field("初始 COD", "unit.initial.cod", initial.cod ?? 0, {min: "0"});
      fields += field("初始 MLSS", "unit.initial.mlss", initial.mlss ?? 0, {min: "0"});
      fields += field("初始 DO", "unit.initial.dissolved_oxygen", initial.dissolved_oxygen ?? 0, {min: "0"});
      if (type === "aerobic") {
        fields += field("KLa 1/h", "unit.kla_h", unit.kla_h, {min: "0"});
        fields += field("DO 设定", "unit.do_setpoint", unit.do_setpoint, {min: "0", max: "10", step: "0.1"});
      }
    } else if (type === "clarifier") {
      fields += field("面积 m²", "unit.area_m2", unit.area_m2, {min: "10"});
      fields += field("深度 m", "unit.depth_m", unit.depth_m, {min: "0.5", step: "0.1"});
      fields += field("层数", "unit.layers", unit.layers, {min: "2", max: "100", step: "1"});
      fields += field("进料层", "unit.feed_layer", unit.feed_layer, {min: "1", max: "99", step: "1"});
    }
    const boundary = type === "influent" || type === "effluent";
    inspector.innerHTML = `
      <div class="inspector-head"><div><h2>${esc(unit.name || unit.id)}</h2><div class="sub">${esc(topologyTypeLabel(type))} · ${esc(unit.id)}</div></div><span class="tag">${esc(type.toUpperCase())}</span></div>
      <div class="inspector-grid">${fields}</div>
      <div class="inspector-actions"><button class="btn" data-action="delete-topology-unit" ${boundary ? "disabled" : ""}>删除节点</button></div>
      <p class="hint">ASM1 的完整组分/初始场可继续在高级 JSON 里改；删除边界节点会被服务端拒绝。</p>
      ${topologyConnectHtml(topology)}`;
  }

  function topologyLocalErrors(topology) {
    const errors = [];
    if (!Array.isArray(topology.units) || !topology.units.length) errors.push("至少一个节点");
    const ids = new Set();
    topology.units.forEach((unit) => { if (ids.has(unit.id)) errors.push(`重复节点 id：${unit.id}`); ids.add(unit.id); });
    const influents = topology.units.filter((unit) => topologyType(unit) === "influent").length;
    const effluents = topology.units.filter((unit) => topologyType(unit) === "effluent").length;
    const reactors = topology.units.filter((unit) => ["aerobic","anoxic","anaerobic"].includes(topologyType(unit)));
    if (influents !== 1) errors.push(`进水节点必须恰好 1 个（当前 ${influents}）`);
    if (effluents !== 1) errors.push(`出水节点必须恰好 1 个（当前 ${effluents}）`);
    if (!reactors.length) errors.push("至少一个反应器");
    topology.units.forEach((unit) => {
      const type = topologyType(unit);
      if (["aerobic","anoxic","anaerobic"].includes(type) && !(num(unit.volume_m3, 0) > 0)) errors.push(`${unit.id} 池容必须为正`);
      if (type === "clarifier" && (!(num(unit.area_m2, 0) > 0) || !(num(unit.depth_m, 0) > 0))) errors.push(`${unit.id} 二沉池几何无效`);
    });
    const edgeIds = new Set();
    topology.connections.forEach((edge) => {
      if (edgeIds.has(edge.id)) errors.push(`重复连接 id：${edge.id}`);
      edgeIds.add(edge.id);
      if (!ids.has(edge.from) || !ids.has(edge.to)) errors.push(`连接 ${edge.id} 端点不存在`);
      if (!(num(edge.flow_m3_h, 0) > 0)) errors.push(`连接 ${edge.id} 流量必须为正`);
      if (edge.from === edge.to) errors.push(`连接 ${edge.id} 是自环`);
    });
    const indegree = new Map(topology.units.map((unit) => [unit.id, 0]));
    const adjacency = new Map(topology.units.map((unit) => [unit.id, []]));
    topology.connections.forEach((edge) => {
      if (edge.recycle === "ras" || edge.recycle === "internal") return;
      if (!adjacency.has(edge.from) || !indegree.has(edge.to)) return;
      adjacency.get(edge.from).push(edge.to);
      indegree.set(edge.to, (indegree.get(edge.to) || 0) + 1);
    });
    const ready = topology.units.filter((unit) => indegree.get(unit.id) === 0).map((unit) => unit.id);
    let visited = 0;
    while (ready.length) {
      const id = ready.shift();
      visited++;
      (adjacency.get(id) || []).forEach((target) => {
        indegree.set(target, indegree.get(target) - 1);
        if (indegree.get(target) === 0) ready.push(target);
      });
    }
    if (visited !== topology.units.length) errors.push("非回流边形成环；回流边请标记为 internal/RAS");
    return errors;
  }

  function scheduleTopologyValidation() {
    clearTimeout(state.topologyValidationTimer);
    const seq = ++state.topologyValidationSeq;
    state.topologyValidationTimer = setTimeout(async () => {
      if (state.model !== "asm1" || seq !== state.topologyValidationSeq) return;
      try {
        const result = await api("/api/v1/topologies/validate", {
          method: "POST",
          body: JSON.stringify(state.config),
        });
        if (seq !== state.topologyValidationSeq) return;
        $("#stage-validation").textContent = `${result.units} 节点 · ${result.connections} 连接 · 服务端已编译`;
        $("#stage-validation").style.color = "";
      } catch (error) {
        if (seq !== state.topologyValidationSeq) return;
        $("#stage-validation").textContent = `服务端：${error.message}`;
        $("#stage-validation").style.color = "var(--red)";
      }
    }, 350);
  }

  function setTopologyPath(path, value) {
    const topology = getTopology();
    if (!topology) return;
    const parts = path.split(".");
    if (parts[0] === "unit") {
      const unit = topologySelectedUnit();
      if (!unit) return;
      let target = unit;
      for (let i = 1; i < parts.length - 1; i++) target = target[parts[i]];
      target[parts[parts.length - 1]] = value;
      if (parts[1] === "type") {
        if (value !== "aerobic") { unit.kla_h = 0; unit.do_setpoint = 0; }
        else if (!(num(unit.kla_h, 0) > 0)) { unit.kla_h = 240; unit.do_setpoint = 2; }
      }
      return;
    }
    if (parts[0] === "edge") {
      const edge = topology.connections.find((item) => item.id === state.selected.id);
      if (!edge) return;
      edge[parts[1]] = value;
      if (parts[1] === "recycle") edge.stream = value === "none" ? "process" : "recycle";
    }
  }

  function uniqueTopologyId(topology, prefix) {
    let counter = 1;
    while (topology.units.some((unit) => unit.id === `${prefix}-${counter}`)) counter++;
    return `${prefix}-${counter}`;
  }

  function topologySnapshot() {
    return {config: clone(state.config), selected: clone(state.selected)};
  }

  function pushTopologyHistory() {
    if (!state.config || !(isTopologyModel(state.model) || isVisualModel(state.model))) return;
    state.topologyHistory.push(topologySnapshot());
    if (state.topologyHistory.length > 50) state.topologyHistory.shift();
    state.topologyFuture = [];
    updateTopologyHistoryButtons();
  }

  function updateTopologyHistoryButtons() {
    const undo = $("#topo-undo");
    const redo = $("#topo-redo");
    const csUndo = $("#cs-undo");
    const csRedo = $("#cs-redo");
    if (undo) undo.disabled = !state.topologyHistory.length;
    if (redo) redo.disabled = !state.topologyFuture.length;
    if (csUndo) csUndo.disabled = !state.topologyHistory.length;
    if (csRedo) csRedo.disabled = !state.topologyFuture.length;
  }

  function restoreTopologySnapshot(snapshot) {
    state.config = clone(snapshot.config);
    state.selected = clone(snapshot.selected);
    validate();
    renderFlow();
    renderInspector();
    updateTopologyHistoryButtons();
  }

  function undoTopology() {
    if (!state.topologyHistory.length) return;
    state.topologyFuture.push(topologySnapshot());
    const previous = state.topologyHistory.pop();
    restoreTopologySnapshot(previous);
    toast("已撤销上一步配置编辑。");
  }

  function redoTopology() {
    if (!state.topologyFuture.length) return;
    state.topologyHistory.push(topologySnapshot());
    const next = state.topologyFuture.pop();
    restoreTopologySnapshot(next);
    toast("已重做配置编辑。");
  }

  function addTopologyUnit(type) {
    const topology = getTopology();
    if (!topology) return;
    if (type === "effluent" && topology.units.some((unit) => topologyType(unit) === "effluent")) {
      toast("已经有一个出水节点，不能重复添加。", "warn");
      return;
    }
    const anchor = topologySelectedUnit();
    const template = topology.units.find((unit) => ["aerobic","anoxic","anaerobic"].includes(topologyType(unit)));
    const initial = clone(template?.initial || {cod: 3500, nh4_n: 30, no3_n: 2, tp: 4, dissolved_oxygen: 2, alkalinity: 200, mlss: 2500, temperature_c: 20});
    const prefix = ({aerobic:"aer", anoxic:"anx", anaerobic:"ana", clarifier:"clr", effluent:"out", waste:"was"})[type] || "unit";
    const id = uniqueTopologyId(topology, prefix);
    let unit;
    if (["aerobic","anoxic","anaerobic"].includes(type)) {
      unit = {
        id, name: `${topologyTypeLabel(type)}池 ${id}`, type, volume_m3: 4000, initial,
        kla_h: type === "aerobic" ? 240 : 0,
        do_setpoint: type === "aerobic" ? 2 : 0,
      };
    } else if (type === "clarifier") {
      unit = {
        id, name: `二沉池 ${id}`, type, area_m2: 1500, depth_m: 4, layers: 10, feed_layer: 6,
        settling: clone(topology.units.find((item) => topologyType(item) === "clarifier")?.settling || {
          v_max_m_per_d: 474, x_max_g_per_m3: 3000, x_min_g_per_m3: 0.001,
          a_per_g_per_m3: 0.000576, b_per_g_per_m3: 0.00286,
        }),
      };
    } else if (type === "effluent") {
      unit = {id, name: "出水", type: "effluent"};
    } else if (type === "waste") {
      unit = {id, name: "废弃", type: "waste"};
    } else return;
    pushTopologyHistory();
    topology.units.push(unit);
    // If a reactor is inserted after a selected node, split its existing forward edge
    // so the new node is not silently disconnected.
    if (["aerobic","anoxic","anaerobic"].includes(type) && anchor) {
      const outgoing = topology.connections.find((edge) => edge.from === anchor.id && edge.recycle !== "ras" && edge.recycle !== "internal");
      if (outgoing) {
        topology.connections = topology.connections.filter((edge) => edge.id !== outgoing.id);
        topology.connections.push({id: `${anchor.id}-${id}`, from: anchor.id, to: id, flow_m3_h: outgoing.flow_m3_h});
        topology.connections.push({id: `${id}-${outgoing.to}`, from: id, to: outgoing.to, flow_m3_h: outgoing.flow_m3_h});
      }
    }
    state.selected = {type: "unit", id};
    validate(); renderFlow(); renderInspector();
    toast(`已新增 ${unit.name}；若未自动接入，请用“新增连接”补边。`);
  }

  function deleteTopologyUnit() {
    const topology = getTopology();
    const unit = topologySelectedUnit();
    if (!topology || !unit) return;
    const type = topologyType(unit);
    if (type === "influent" || type === "effluent") { toast("进水/出水边界不能删除。", "warn"); return; }
    const reactors = topology.units.filter((item) => ["aerobic","anoxic","anaerobic"].includes(topologyType(item)));
    if (["aerobic","anoxic","anaerobic"].includes(type) && reactors.length <= 1) { toast("至少保留一个反应器。", "warn"); return; }
    pushTopologyHistory();
    // When a reactor sits on a single forward chain, bridge the predecessor to
    // the successor instead of leaving both sides disconnected. Recycle edges
    // attached to the deleted node are intentionally dropped.
    let bridging = null;
    if (["aerobic","anoxic","anaerobic"].includes(type)) {
      const isProcess = (edge) => !edge.recycle || edge.recycle === "none";
      const incoming = topology.connections.filter((edge) => edge.to === unit.id && isProcess(edge));
      const outgoing = topology.connections.filter((edge) => edge.from === unit.id && isProcess(edge));
      if (incoming.length === 1 && outgoing.length === 1 && Math.abs(num(incoming[0].flow_m3_h, 0) - num(outgoing[0].flow_m3_h, 0)) < 1e-6) {
        let counter = 1;
        while (topology.connections.some((edge) => edge.id === `edge-${counter}`)) counter++;
        bridging = {id: `edge-${counter}`, from: incoming[0].from, to: outgoing[0].to, flow_m3_h: num(incoming[0].flow_m3_h, 0), stream: "process"};
      }
    }
    topology.units = topology.units.filter((item) => item.id !== unit.id);
    topology.connections = topology.connections.filter((edge) => edge.from !== unit.id && edge.to !== unit.id);
    if (bridging) topology.connections.push(bridging);
    state.selected = {type: "unit", id: topology.units[0]?.id};
    validate(); renderFlow(); renderInspector();
    toast(bridging ? `已删除 ${unit.name || unit.id}，并桥接 ${bridging.from} → ${bridging.to}。` : `已删除 ${unit.name || unit.id} 及其连接。`);
  }

  function deleteTopologyEdge() {
    const topology = getTopology();
    if (!topology || state.selected.type !== "edge") return;
    pushTopologyHistory();
    topology.connections = topology.connections.filter((edge) => edge.id !== state.selected.id);
    state.selected = {type: "unit", id: topology.units[0]?.id};
    validate(); renderFlow(); renderInspector();
  }

  function addTopologyEdge() {
    const topology = getTopology();
    if (!topology) return;
    const from = $("#topo-edge-from")?.value;
    const to = $("#topo-edge-to")?.value;
    const flow = Math.max(1, num($("#topo-edge-flow")?.value, 1000));
    const recycle = $("#topo-edge-recycle")?.value || "none";
    if (!from || !to || from === to) { toast("起点和终点必须是不同的节点。", "error"); return; }
    const existing = topology.connections.find((edge) => edge.from === from && edge.to === to);
    if (existing) { toast("这条连接已存在，请直接编辑它的流量/类型。", "warn"); return; }
    pushTopologyHistory();
    let counter = 1;
    while (topology.connections.some((edge) => edge.id === `edge-${counter}`)) counter++;
    topology.connections.push({id: `edge-${counter}`, from, to, flow_m3_h: flow, stream: recycle === "none" ? "process" : "recycle", recycle});
    state.selected = {type: "edge", id: topology.connections[topology.connections.length - 1].id};
    validate(); renderFlow(); renderInspector();
    toast("已加入连接；服务端会检查节点流量平衡。");
  }

  function bindControlId(bind) {
    return `field-${String(bind || "").replace(/[^a-zA-Z0-9_-]/g, "-")}`;
  }

  function field(label, bind, value, options = {}) {
    const { type = "number", step = "any", min = "", max = "", span = "" } = options;
    const id = bindControlId(bind);
    return `<div class="field ${span}"><label for="${id}">${esc(label)}</label><input id="${id}" class="control ${type === "number" ? "mono" : ""}" data-bind="${esc(bind)}" type="${type}" value="${esc(value)}" ${step ? `step="${step}"` : ""} ${min ? `min="${min}"` : ""} ${max ? `max="${max}"` : ""}></div>`;
  }

  function selectField(label, bind, value, entries, span = "") {
    const id = bindControlId(bind);
    return `<div class="field ${span}"><label for="${id}">${esc(label)}</label><select id="${id}" class="control" data-bind="${esc(bind)}">${entries.map(([key, text]) => `<option value="${esc(key)}" ${String(value) === String(key) ? "selected" : ""}>${esc(text)}</option>`).join("")}</select></div>`;
  }

  // Update only the affected flow node after an inline parameter edit. Rebuilding
  // #flow on every blur destroyed the node/toolbar button the user was about to
  // click, so the first click was silently swallowed.
  function refreshFlowAfterEdit(bind) {
    if (isTopologyModel(state.model)) {
      if (bind === "unit.name" || bind.startsWith("unit.")) {
        const unit = topologySelectedUnit();
        if (!unit) return;
        const node = document.querySelector(`.topo-unit[data-unit-id="${CSS.escape(unit.id)}"]`);
        if (!node) return;
        const strong = node.querySelector("strong");
        if (strong) strong.textContent = unit.name || unit.id;
        const small = node.querySelector("small");
        if (small) small.textContent = topologyNodeSummary(unit);
      } else if (bind === "edge.flow_m3_h") {
        const edge = getTopology()?.connections.find((item) => item.id === state.selected.id);
        const label = document.querySelector(`.topo-edge-label[data-edge-id="${CSS.escape(state.selected.id || "")}"]`);
        if (edge && label) label.textContent = `${fmt(edge.flow_m3_h, 0)}${edge.recycle === "ras" || edge.recycle === "internal" ? ` · ${edge.recycle.toUpperCase()}` : ""}`;
      }
      return;
    }
    if (!isVisualModel(state.model)) return;
    const plant = getPlant();
    if (!plant) return;
    if (bind.startsWith("reactor.")) {
      const index = state.selected.index;
      const reactor = plant.reactors?.[index];
      const node = document.querySelector(`.reactor-node[data-reactor-index="${index}"]`);
      if (!reactor || !node) return;
      const h = node.querySelector("h3");
      if (h) h.textContent = reactor.name || reactor.id || `反应器 ${index + 1}`;
      const meta = node.querySelector(".n-meta");
      if (meta) meta.textContent = `${fmt(reactor.volume_m3, 0)} m³ · ${fmt(reactor.temperature_c, 1)}°C`;
      const foot = node.querySelector(".n-foot");
      if (foot) foot.innerHTML = `<span>KLa ${fmt(reactor.kla_h, 0)}</span><span>DO ${fmt(reactor.do_setpoint, 1)}</span>`;
      const maxVol = Math.max(1, ...(plant.reactors || []).map((item) => num(item.volume_m3, 0)));
      const track = node.querySelector(".vol-track i");
      if (track) track.style.width = `${Math.max(6, Math.round(num(reactor.volume_m3, 0) / maxVol * 100))}%`;
    } else if (bind.startsWith("influent.")) {
      const feed = plant.influent || {};
      const small = document.querySelector('.terminal[data-select="influent"] small');
      if (small) small.innerHTML = `${fmt(feed.flow_m3_h, 0)} m³/h<br><span class="faint">NH₄ ${fmt(feed.state?.snh4)}</span>`;
    } else if (bind.startsWith("clarifier.")) {
      const clarifier = plant.clarifier;
      const node = document.querySelector('.clarifier-node[data-select="clarifier"]');
      if (!clarifier || !node) return;
      const h = node.querySelector("h3");
      if (h) h.textContent = clarifier.name || "二沉池";
      const metrics = node.querySelector(".c-metrics");
      if (metrics) metrics.innerHTML = `<span>A ${fmt(clarifier.area_m2, 0)} m²</span><span>WAS ${fmt(clarifier.was_flow_m3_h, 0)}</span>`;
      const ras = node.querySelector(".ras");
      if (ras) ras.textContent = `RAS ${fmt(clarifier.ras_flow_m3_h, 0)}`;
    } else if (bind.startsWith("effluent.")) {
      const small = document.querySelector(".terminal.out small");
      if (small) small.innerHTML = `${fmt(plant.effluent?.flow_m3_h ?? plant.influent?.flow_m3_h, 0)} m³/h<br><span class="faint">${plant.tertiary ? "三级过滤后" : "二沉池后"}</span>`;
    }
  }

  function renderInspector() {
    const inspector = $("#inspector");
    if (isTopologyModel(state.model)) { renderTopologyInspector(); return; }
    const plant = getPlant();
    if (state.model === "adm1" || state.model === "sludge-line") {
      const config = state.config || {};
      const facts = state.model === "adm1"
        ? [["体积", `${fmt(config.volume_m3, 0)} m³`], ["进料", `${fmt(config.flow_m3_per_d, 0)} m³/d`], ["温度", `${fmt(config.temperature_k, 1)} K`], ["气液比", fmt(config.gas_volume_ratio, 2)]]
        : [["进料", `${fmt(config.feed?.flow_m3_per_d, 0)} m³/d`], ["消化器", `${fmt(config.digester_volume_m3, 0)} m³`], ["温度", `${fmt(config.temperature_k, 1)} K`], ["泥饼 TS", `${fmt(config.dewatering?.cake_ts_kg_per_m3, 1)} kg/m³`]];
      inspector.innerHTML = `<div class="inspector-head"><div><h2>${state.model === "adm1" ? "ADM1 消化器" : "泥线边界"}</h2><div class="sub">只读摘要 · 高级 JSON 可改完整参数</div></div><span class="tag">${esc(state.model)}</span></div>
        <div class="special-facts">${facts.map(([key, value]) => `<div><span>${esc(key)}</span><b>${esc(value)}</b></div>`).join("")}</div>
        <div class="inspector-empty">画布展示主物料流；动力学参数、初始状态与消化器气体初值仍在“高级 JSON”编辑。运行参数在左侧设置，提交后进入同一持久队列。</div>`;
      return;
    }
    if (!isVisualModel(state.model) || !plant) {
      inspector.innerHTML = `<div class="inspector-head"><div><h2>JSON 配置</h2><div class="sub">该模型在画布上不展开 A2O 节点</div></div><span class="tag">${esc(state.model)}</span></div><div class="inspector-empty">当前模型的完整参数在高级 JSON 中编辑。运行参数仍可在左侧设置；服务端会按模型类型做校验。</div>`;
      return;
    }
    const selected = state.selected;
    const trainPrefix = isParallelModel(state.model) ? `${trainLabel()} · ` : "";
    if (selected.type === "reactor") {
      const reactor = Array.isArray(plant.reactors) ? plant.reactors[selected.index] : null;
      if (!reactor && Array.isArray(plant.reactors) && plant.reactors.length) { state.selected = {type: "reactor", index: 0}; return renderInspector(); }
      if (!reactor) {
        inspector.innerHTML = `<div class="inspector-head"><div><h2>工艺链没有反应器</h2><div class="sub">至少需要一个反应器</div></div><span class="tag">EMPTY</span></div><div class="inspector-empty">当前配置没有反应器；请从左侧选择预设恢复，或用「+ 反应器」新增后编辑。</div>`;
        return;
      }
      inspector.innerHTML = `
        <div class="inspector-head"><div><h2>${esc(reactor.name || reactor.id)}</h2><div class="sub">${trainPrefix}反应器 ${selected.index + 1} / ${plant.reactors.length} · ${esc(reactor.id)}</div></div><span class="tag">${esc(reactor.kind)}</span></div>
        <div class="inspector-grid">
          ${field("名称", "reactor.name", reactor.name, {type: "text", span: "span2"})}
          ${selectField("池型", "reactor.kind", reactor.kind, [["anaerobic","厌氧"],["anoxic","缺氧"],["aerobic","好氧"]])}
          ${field("池容 m³", "reactor.volume_m3", reactor.volume_m3, {min: "1", step: "1"})}
          ${field("温度 °C", "reactor.temperature_c", reactor.temperature_c, {step: "0.1"})}
          ${field("KLa 1/h", "reactor.kla_h", reactor.kla_h, {min: "0"})}
          ${field("DO 设定 mg/L", "reactor.do_setpoint", reactor.do_setpoint, {min: "0", max: "10", step: "0.1"})}
        </div>
        <div class="inspector-actions">
          <button class="btn ghost" data-action="move-up">↑ 前移</button>
          <button class="btn ghost" data-action="move-down">↓ 后移</button>
          <button class="btn ghost" data-action="duplicate-reactor">复制</button>
          <button class="btn" data-action="delete-reactor">删除</button>
        </div>`;
      return;
    }
    if (selected.type === "clarifier") {
      const c = plant.clarifier || {};
      const reactorOptions = plant.reactors.map((r, index) => [index, r.name || r.id]);
      inspector.innerHTML = `
        <div class="inspector-head"><div><h2>二沉池 / 固液分离</h2><div class="sub">${trainPrefix}Takács 多层沉降 · 10 层默认</div></div><span class="tag">SETTLER</span></div>
        <div class="inspector-grid">
          ${field("面积 m²", "clarifier.area_m2", c.area_m2, {min: "10"})}
          ${field("深度 m", "clarifier.depth_m", c.depth_m, {min: "0.5", step: "0.1"})}
          ${field("层数", "clarifier.layers", c.layers, {min: "2", max: "20", step: "1"})}
          ${field("进料层", "clarifier.feed_layer", c.feed_layer, {min: "1", max: "20", step: "1"})}
          ${selectField("RAS 回流到", "clarifier.ras_reactor", c.ras_reactor, reactorOptions)}
          ${field("RAS m³/h", "clarifier.ras_flow_m3_h", c.ras_flow_m3_h, {min: "0"})}
          ${field("WAS m³/h", "clarifier.was_flow_m3_h", c.was_flow_m3_h, {min: "0"})}
        </div>
        <p class="hint">沉降速度曲线 settling 保留在高级 JSON；这里只改几何与回流。</p>`;
      return;
    }
    if (selected.type === "recycle") {
      const recycle = (plant.internal_recycles || [])[selected.index];
      if (!recycle) { state.selected = {type: "influent"}; return renderInspector(); }
      const ids = plant.reactors.map((r, index) => [index, r.name || r.id]);
      inspector.innerHTML = `
        <div class="inspector-head"><div><h2>内回流</h2><div class="sub">硝酸盐从好氧末端回到缺氧区</div></div><span class="tag">RECYCLE</span></div>
        <div class="inspector-grid">
          ${selectField("从", "recycle.from", recycle.from, ids)}
          ${selectField("到", "recycle.to", recycle.to, ids)}
          ${field("流量 m³/h", "recycle.flow_m3_h", recycle.flow_m3_h, {min: "0"})}
        </div>
        <div class="inspector-actions"><button class="btn" data-action="delete-recycle">删除回流</button></div>`;
      return;
    }
    if (selected.type === "pac") {
      const pac = plant.pac || {};
      inspector.innerHTML = `
        <div class="inspector-head"><div><h2>PAC 化学除磷</h2><div class="sub">投加到指定好氧池，按 Al₂O₃ 品位折算金属当量</div></div><span class="tag">CHEM</span></div>
        <div class="inspector-grid">
          ${selectField("投加点", "pac.reactor", pac.reactor, plant.reactors.filter((r) => r.kind === "aerobic").map((r, index) => [index, r.name || r.id]), "span2")}
          ${field("产品剂量 mg/L", "pac.dose_mg_l", pac.dose_mg_l, {min: "0"})}
          ${field("Al₂O₃ 品位", "pac.al2o3_fraction", pac.al2o3_fraction, {min: "0", max: "1", step: "0.01"})}
          ${field("MeOH / Al", "pac.meoh_per_al", pac.meoh_per_al, {min: "0", step: "0.1"})}
        </div>
        <p class="hint">PAC 化学除磷模型只区分三价金属当量，不区分 Al/Fe 形态。</p>`;
      return;
    }
    if (selected.type === "tertiary") {
      const t = plant.tertiary || {};
      inspector.innerHTML = `
        <div class="inspector-head"><div><h2>三级过滤 / PO₄ 抛光</h2><div class="sub">二沉池后理想化 TSS 捕集 + 经验 PO₄ 去除</div></div><span class="tag">POLISH</span></div>
        <div class="inspector-grid">
          ${field("TSS 去除率", "tertiary.tss_removal_fraction", t.tss_removal_fraction, {min: "0", max: "1", step: "0.01"})}
          ${field("PO₄ 去除率", "tertiary.po4_removal_fraction", t.po4_removal_fraction, {min: "0", max: "1", step: "0.01"})}
        </div>
        <p class="hint">这是边界模型，不模拟滤池反冲洗、滤料级配和穿透。</p>`;
      return;
    }
    if (selected.type === "influent") {
      const inf = plant.influent || {};
      const st = inf.state || {};
      inspector.innerHTML = `
        <div class="inspector-head"><div><h2>进水边界</h2><div class="sub">${trainPrefix}全厂 COD / N / P 的外部输入</div></div><span class="tag">INFLUENT</span></div>
        <div class="inspector-grid">
          ${field("流量 m³/h", "influent.flow_m3_h", inf.flow_m3_h, {min: "1"})}
          ${field("NH₄-N mg/L", "influent.state.snh4", st.snh4, {min: "0"})}
          ${field("PO₄-P mg/L", "influent.state.spo4", st.spo4, {min: "0"})}
          ${field("易降解 COD", "influent.state.sf", st.sf, {min: "0"})}
          ${field("发酵产物", "influent.state.sa", st.sa, {min: "0"})}
          ${field("惰性 COD", "influent.state.si", st.si, {min: "0"})}
          ${field("慢速 COD", "influent.state.xs", st.xs, {min: "0"})}
          ${field("惰性颗粒", "influent.state.xi", st.xi, {min: "0"})}
          ${field("异养菌 XH", "influent.state.xh", st.xh, {min: "0"})}
        </div>
        <p class="hint">完整 18 组分状态在高级 JSON；这里暴露最常改的进水边界。</p>`;
      return;
    }
    inspector.innerHTML = `<div class="inspector-empty">点选流程节点后编辑参数；也可点“高级 JSON”直接改完整配置。</div>`;
  }

  function renderStageChips() {
    const plant = getPlant();
    const pac = $("#select-pac");
    const tertiary = $("#select-tertiary");
    const visual = isVisualModel(state.model) && !!plant;
    pac.disabled = !visual || !plant?.pac;
    tertiary.disabled = !visual || !plant?.tertiary;
    pac.textContent = plant?.pac ? `PAC ${fmt(plant.pac.dose_mg_l, 0)} mg/L` : "无 PAC";
    tertiary.textContent = plant?.tertiary ? `三级过滤 ${fmt(plant.tertiary.tss_removal_fraction * 100, 0)}/${fmt(plant.tertiary.po4_removal_fraction * 100, 0)}` : "无三级过滤";
    pac.classList.toggle("active", state.selected.type === "pac");
    tertiary.classList.toggle("active", state.selected.type === "tertiary");
  }

  function addRecycle() {
    const plant = getPlant();
    if (!plant || !Array.isArray(plant.reactors)) return;
    const aerobic = plant.reactors.map((reactor, index) => ({reactor, index})).filter((item) => item.reactor.kind === "aerobic");
    const anoxic = plant.reactors.map((reactor, index) => ({reactor, index})).filter((item) => item.reactor.kind === "anoxic");
    const from = aerobic.length ? aerobic[aerobic.length - 1].index : Math.max(0, plant.reactors.length - 1);
    const to = anoxic.length ? anoxic[0].index : 0;
    plant.internal_recycles = plant.internal_recycles || [];
    plant.internal_recycles.push({from, to, flow_m3_h: 1000});
    state.selected = {type: "recycle", index: plant.internal_recycles.length - 1};
    validate(); renderFlow(); renderInspector();
    toast("已新增内回流，检查起点、终点和流量。");
  }

  function addReactor() {
    if (isTopologyModel(state.model)) { addTopologyUnit("aerobic"); return; }
    const plant = getPlant();
    if (!plant || !Array.isArray(plant.reactors)) return;
    const template = clone(plant.reactors[plant.reactors.length - 1] || {});
    const aerobicCount = plant.reactors.filter((r) => r.kind === "aerobic").length + 1;
    const id = `aerobic-${aerobicCount}`;
    const node = {
      id,
      name: `好氧池 ${aerobicCount}`,
      kind: "aerobic",
      volume_m3: 4000,
      temperature_c: template.temperature_c ?? 20,
      kla_h: 240,
      do_setpoint: 2,
      initial: template.initial || {},
    };
    plant.reactors.push(node);
    state.selected = {type: "reactor", index: plant.reactors.length - 1};
    validate(); renderFlow(); renderInspector();
    toast(`已新增 ${node.name}，记得检查内回流端点。`);
  }

  function reorderReactors(from, to) {
    const plant = getPlant();
    if (!plant || !plant.reactors || from === to) return;
    const before = plant.reactors.slice();
    const [node] = plant.reactors.splice(from, 1);
    plant.reactors.splice(to, 0, node);
    const newIndex = new Map(plant.reactors.map((reactor, position) => [reactor, position]));
    const remap = (value) => {
      const reactor = before[Number(value)];
      return reactor ? newIndex.get(reactor) : value;
    };
    (plant.internal_recycles || []).forEach((recycle) => {
      recycle.from = remap(recycle.from);
      recycle.to = remap(recycle.to);
    });
    if (plant.clarifier) plant.clarifier.ras_reactor = remap(plant.clarifier.ras_reactor);
    if (plant.pac) plant.pac.reactor = remap(plant.pac.reactor);
    state.selected = {type: "reactor", index: to};
    validate(); renderFlow(); renderInspector();
  }

  function moveReactor(delta) {
    const plant = getPlant();
    const index = state.selected.index;
    const target = index + delta;
    if (!plant || !plant.reactors || target < 0 || target >= plant.reactors.length) return;
    reorderReactors(index, target);
  }

  function deleteReactor() {
    const plant = getPlant();
    const index = state.selected.index;
    if (!plant || plant.reactors.length <= 1) { toast("至少保留一个反应器。", "warn"); return; }
    const [removed] = plant.reactors.splice(index, 1);
    const remapAfterDelete = (value) => {
      const n = Number(value);
      if (n === index) return null;
      return n > index ? n - 1 : n;
    };
    plant.internal_recycles = (plant.internal_recycles || []).filter((recycle) => {
      const from = remapAfterDelete(recycle.from);
      const to = remapAfterDelete(recycle.to);
      if (from === null || to === null) return false;
      recycle.from = from;
      recycle.to = to;
      return true;
    });
    if (plant.clarifier) {
      const ras = remapAfterDelete(plant.clarifier.ras_reactor);
      plant.clarifier.ras_reactor = ras === null ? 0 : ras;
    }
    if (plant.pac) {
      const pac = remapAfterDelete(plant.pac.reactor);
      plant.pac.reactor = pac === null ? (plant.reactors.find((r) => r.kind === "aerobic") ? plant.reactors.indexOf(plant.reactors.find((r) => r.kind === "aerobic")) : 0) : pac;
    }
    state.selected = {type: "reactor", index: Math.min(index, plant.reactors.length - 1)};
    validate(); renderFlow(); renderInspector();
    toast(`已删除 ${removed.name || removed.id}。`);
  }

  function validate() {
    const output = $("#stage-validation");
    if (isParallelModel(state.model)) {
      const trains = getParallelTrains() || [];
      if (!trains.length) { output.textContent = "多系列配置缺失"; output.style.color = "var(--red)"; return false; }
      const errors = [];
      trains.forEach((plant, trainIndex) => {
        const label = trainLabel(trainIndex);
        const reactors = plant.reactors || [];
        if (!reactors.length) errors.push(`${label} 至少一个反应器`);
        const ids = new Set();
        reactors.forEach((r) => { if (ids.has(r.id)) errors.push(`${label} 重复 id：${r.id}`); ids.add(r.id); });
        const validIndex = (value) => Number.isInteger(Number(value)) && Number(value) >= 0 && Number(value) < reactors.length;
        (plant.internal_recycles || []).forEach((r) => {
          if (!validIndex(r.from) || !validIndex(r.to)) errors.push(`${label} 内回流端点越界：${r.from} → ${r.to}`);
        });
        if (plant.clarifier && !validIndex(plant.clarifier.ras_reactor)) errors.push(`${label} RAS 端点越界：${plant.clarifier.ras_reactor}`);
        if (plant.pac && !validIndex(plant.pac.reactor)) errors.push(`${label} PAC 投加点越界：${plant.pac.reactor}`);
        if (!(num(plant.influent?.flow_m3_h, 0) > 0)) errors.push(`${label} 进水流量必须为正`);
      });
      if (errors.length) { output.textContent = errors[0]; output.style.color = "var(--red)"; return false; }
      const totalReactors = trains.reduce((sum, plant) => sum + (plant.reactors?.length || 0), 0);
      const totalFlow = trains.reduce((sum, plant) => sum + num(plant.influent?.flow_m3_h, 0), 0);
      output.textContent = `${trains.length} 系列 · ${totalReactors} 池 · 总进水 ${fmt(totalFlow, 0)} m³/h`;
      output.style.color = "";
      return true;
    }
    if (isTopologyModel(state.model)) {
      const topology = getTopology();
      if (!topology) { output.textContent = "拓扑配置缺失"; output.style.color = "var(--red)"; return false; }
      const errors = topologyLocalErrors(topology);
      if (errors.length) { output.textContent = errors[0]; output.style.color = "var(--red)"; return false; }
      const recycleCount = topology.connections.filter((edge) => ["ras", "internal"].includes(edge.recycle)).length;
      output.textContent = `${topology.units.length} 节点 · ${topology.connections.length} 连接 · ${recycleCount} 回流`;
      output.style.color = "";
      scheduleTopologyValidation();
      return true;
    }
    const plant = getPlant();
    if (!isVisualModel(state.model) || !plant) {
      output.textContent = "JSON 模式 · 服务端校验";
      return true;
    }
    const errors = [];
    if (!Array.isArray(plant.reactors) || plant.reactors.length === 0) errors.push("至少一个反应器");
    const ids = new Set();
    (plant.reactors || []).forEach((r) => { if (ids.has(r.id)) errors.push(`重复 id：${r.id}`); ids.add(r.id); });
    const count = plant.reactors.length;
    const validIndex = (value) => Number.isInteger(Number(value)) && Number(value) >= 0 && Number(value) < count;
    (plant.internal_recycles || []).forEach((r) => {
      if (!validIndex(r.from) || !validIndex(r.to)) errors.push(`内回流端点越界：${r.from} → ${r.to}`);
    });
    if (plant.clarifier && !validIndex(plant.clarifier.ras_reactor)) errors.push(`RAS 端点越界：${plant.clarifier.ras_reactor}`);
    if (plant.pac && !validIndex(plant.pac.reactor)) errors.push(`PAC 投加点越界：${plant.pac.reactor}`);
    if (errors.length) {
      output.textContent = errors[0];
      output.style.color = "var(--red)";
      return false;
    }
    output.textContent = `${plant.reactors.length} 池 · ${plant.internal_recycles?.length || 0} 内回流 · ${plant.clarifier ? "1 二沉池" : "无二沉池"}`;
    output.style.color = "";
    return true;
  }

  function requestBody() {
    if (!state.config) throw new Error("没有可提交的配置");
    const name = state.name.trim() || nowName();
    return {
      name,
      model: state.model,
      config: clone(state.config),
      duration_min: Math.max(1, state.durationMin),
      dt_min: state.dtMin,
      sample_every_min: Math.max(1, state.sampleEveryMin),
      sludge_days: state.sludgeDays,
      sludge_dt_days: state.sludgeDtDays,
    };
  }

  function runFormIssue() {
    const days = isDaysModel(state.model);
    const durationEl = $("#duration");
    const sampleEl = $("#sample-every");
    const dtEl = $("#dt");
    const sludgeEl = $("#sludge-days");
    const durationRaw = String(durationEl?.value ?? "").trim();
    const durationValue = Number(durationRaw);
    if (!durationRaw || !Number.isFinite(durationValue) || durationValue <= 0 || (!days && !Number.isInteger(durationValue))) {
      return {el: durationEl, message: days ? "模拟时长需为大于 0 的天数。" : "模拟时长需为大于 0 的整数分钟。"};
    }
    if (days && durationValue > 365) return {el: durationEl, message: "模拟时长不能超过 365 天。"};
    if (!days && durationValue > 525600) return {el: durationEl, message: "模拟时长不能超过 525600 分钟（365 天）。"};
    const durationMin = days ? durationValue * 1440 : durationValue;
    const sampleRaw = String(sampleEl?.value ?? "").trim();
    const sampleValue = Number(sampleRaw);
    if (!sampleRaw || !Number.isFinite(sampleValue) || sampleValue <= 0 || !Number.isInteger(sampleValue)) {
      return {el: sampleEl, message: "采样间隔需为大于 0 的整数分钟。"};
    }
    const dtRaw = String(dtEl?.value ?? "").trim();
    const dtValue = Number(dtRaw);
    if (!dtRaw || !Number.isFinite(dtValue) || dtValue <= 0) return {el: dtEl, message: days ? "泥线步长需为大于 0 的天数。" : "仿真步长需为大于 0 的分钟数。"};
    if (!days && dtValue > 1) return {el: dtEl, message: "仿真步长不能超过 1 分钟。"};
    const steps = days ? Math.max(state.sludgeDays, durationValue) / dtValue : durationMin / dtValue;
    if (Number.isFinite(steps) && steps > 5000000) return {el: dtEl, message: "积分步数过多（超过 500 万步），请增大步长或缩短模拟时长。"};
    if (!$("#sludge-days-wrap")?.classList.contains("hidden")) {
      const sludgeRaw = String(sludgeEl?.value ?? "").trim();
      const sludgeValue = Number(sludgeRaw);
      if (!sludgeRaw || !Number.isFinite(sludgeValue) || sludgeValue < 1 || sludgeValue > 3650 || !Number.isInteger(sludgeValue)) {
        return {el: sludgeEl, message: "泥线天数需为 1–3650 的整数天。"};
      }
    }
    return null;
  }

  async function launch() {
    if (state.busy) return;
    if (!validate()) { toast("配置有断链，先修正再提交。", "error"); return; }
    const issue = runFormIssue();
    if (issue) {
      toast(issue.message, "warn");
      issue.el?.focus?.();
      return;
    }
    setBusy(true);
    try {
      const body = requestBody();
      const idempotency = `ui-${crypto.randomUUID ? crypto.randomUUID() : Date.now()}`;
      const response = await fetch("/api/v1/experiments", {
        method: "POST",
        headers: authHeaders({"Content-Type": "application/json", "Idempotency-Key": idempotency}),
        body: JSON.stringify(body),
      });
      const text = await response.text();
      let payload = null;
      try { payload = text ? JSON.parse(text) : null; } catch (_) { payload = text; }
      if (!response.ok) {
        const problem = payload && typeof payload === "object" ? payload : {detail: String(payload || response.statusText)};
        const fields = Array.isArray(problem.errors) ? problem.errors.map((e) => `${e.field}: ${e.detail}`).join("\n") : "";
        throw new Error(`[${problem.code || response.status}] ${problem.detail || problem.title || response.statusText}${fields ? `\n${fields}` : ""}`);
      }
      state.activeId = payload.id;
      state.exp = payload;
      state.samples = [];
      renderTelemetry();
      watch(payload.id);
      refreshQueue();
      switchTab("results");
      toast(`实验 ${payload.id.slice(0, 8)} 已入队，正在“实验结果”里跟踪。`);
    } catch (error) {
      toast(error.message, "error");
    } finally {
      setBusy(false);
    }
  }

  function streamNote(text) {
    const el = $("#stream-note");
    if (!el) return;
    el.textContent = text || "";
    el.classList.toggle("hidden", !text);
  }

  function stopWatch() {
    const source = state.source;
    state.source = null;
    streamNote("");
    if (!source) return;
    if (typeof source.close === "function") source.close();
    if (typeof source.stop === "function") source.stop();
  }

  function handleStreamEvent(id, watcher, name, data) {
    if (state.source !== watcher) return;
    if (name === "error") {
      let detail = "unknown";
      try { const payload = JSON.parse(data); detail = payload.detail || payload.code || detail; } catch (_) {}
      toast(`进度流错误：${detail}`, "error");
      stopWatch();
      return;
    }
    if (name !== "experiment") return;
    try {
      const payload = JSON.parse(data);
      watcher.attempt = 0;
      streamNote("");
      state.exp = {...(state.exp || {}), ...payload};
      renderTelemetry();
      if (["succeeded", "failed", "cancelled"].includes(payload.status)) {
        stopWatch();
        loadDetail(id, true);
        refreshQueue();
      }
    } catch (_) { /* keep stream alive */ }
  }

  // EventSource 不能带 Authorization 头，所以进度流改用 fetch + ReadableStream 读取，
  // 和其余接口共用同一个 Bearer Token。断流（服务重启、网络抖动、代理掐断）后按
  // 1s→2s→4s…最多 15s 退避重连；每次重连前先核对实验详情，若断线期间已经跑完，
  // 就直接展示终态并拉采样，不再重开流。
  function watch(id) {
    stopWatch();
    const watcher = { attempt: 0, timer: null, dead: false, controller: null };
    watcher.stop = () => {
      watcher.dead = true;
      if (watcher.timer) { clearTimeout(watcher.timer); watcher.timer = null; }
      if (watcher.controller) { try { watcher.controller.abort(); } catch (_) {} watcher.controller = null; }
    };
    state.source = watcher;

    const reconnect = (reason) => {
      if (watcher.dead || state.source !== watcher) return;
      watcher.attempt += 1;
      const delay = Math.min(15000, 1000 * 2 ** (watcher.attempt - 1));
      streamNote(`${reason}，${Math.round(delay / 1000)} 秒后重连…`);
      watcher.timer = setTimeout(async () => {
        watcher.timer = null;
        if (watcher.dead || state.source !== watcher) return;
        try {
          const detail = await api(`/api/v1/experiments/${encodeURIComponent(id)}`);
          if (watcher.dead || state.source !== watcher) return;
          state.exp = detail;
          renderTelemetry();
          if (["succeeded", "failed", "cancelled"].includes(detail.status)) {
            stopWatch();
            if (detail.status === "succeeded") { state.samples = []; await loadSamples(id); }
            refreshQueue();
            return;
          }
        } catch (error) {
          const status = error.problem?.status;
          if (status === 401) { stopWatch(); toast(`进度流错误：${error.message}`, "error"); return; }
          if (status === 404 || status === 410) { stopWatch(); toast(`实验已不存在：${error.message}`, "error"); refreshQueue(); return; }
          // 其余错误（服务重启中、网络还没回来）保持退避，下一轮再试。
        }
        connect();
      }, delay);
    };

    const connect = () => {
      if (watcher.dead || state.source !== watcher) return;
      const controller = new AbortController();
      watcher.controller = controller;
      (async () => {
        try {
          const response = await fetch(`/api/v1/experiments/${encodeURIComponent(id)}/events`, {
            headers: authHeaders(),
            signal: controller.signal,
            cache: "no-store",
          });
          if (!response.ok || !response.body) {
            let detail = `HTTP ${response.status}`;
            try { const problem = await response.json(); detail = problem.detail || problem.code || detail; } catch (_) {}
            if (response.status === 401) noteUnauthorized();
            if (watcher.dead || state.source !== watcher) return;
            if (response.status === 401 || response.status === 404 || response.status === 410) {
              stopWatch();
              toast(`进度流错误：${detail}`, "error");
              return;
            }
            reconnect(`进度流不可用（HTTP ${response.status}）`);
            return;
          }
          let reader;
          try { reader = response.body.getReader(); } catch (_) { reconnect("浏览器不支持流式读取"); return; }
          const decoder = new TextDecoder();
          let buffer = "";
          for (;;) {
            const chunk = await reader.read();
            if (chunk.done) break;
            buffer += decoder.decode(chunk.value, {stream: true});
            let cut;
            while ((cut = buffer.indexOf("\n\n")) >= 0) {
              const block = buffer.slice(0, cut);
              buffer = buffer.slice(cut + 2);
              let name = "message";
              const data = [];
              block.split(/\r?\n/).forEach((line) => {
                if (line.startsWith("event:")) name = line.slice(6).trim();
                else if (line.startsWith("data:")) data.push(line.slice(5).trimStart());
              });
              if (data.length) handleStreamEvent(id, watcher, name, data.join("\n"));
            }
          }
          if (watcher.dead || state.source !== watcher) return;
          reconnect("进度流已断开");
        } catch (error) {
          if (error && error.name === "AbortError") return;
          if (watcher.dead || state.source !== watcher) return;
          reconnect("进度流中断");
        }
      })();
    };

    connect();
  }

  function showAuthBanner() { $("#auth-banner").classList.remove("hidden"); }
  function hideAuthBanner() { $("#auth-banner").classList.add("hidden"); }
  function noteUnauthorized() {
    // 401: an account session expired/invalid, or a guest tried an action that
    // needs an account. Re-probe instead of freezing the whole read-only UI.
    if (state.accountsEnabled) {
      writeSessionToken("");
      if (state.role === "guest") {
        toast("请先登录或注册后再操作。", "warn");
        return;
      }
      refreshRole({announce: true});
      return;
    }
    // 鉴权仅使用静态 Token 时：立刻按只读收口已经渲染的按钮。
    showAuthBanner();
    if (state.authRequired !== true || state.role !== null) {
      state.authRequired = true;
      state.role = null;
      applyRoleGates();
    }
  }

  function openTokenDialog() {
    const dialog = $("#auth-dialog");
    const input = $("#auth-token-input");
    if (!dialog || !input) return;
    const accountDialog = $("#account-dialog");
    if (accountDialog?.open && typeof accountDialog.close === "function") accountDialog.close();
    input.value = sessionStorage.getItem("aquapilot-token") || "";
    if (typeof dialog.showModal === "function") dialog.showModal();
    else dialog.setAttribute("open", "");
    input.focus();
    input.select();
  }

  function applyTokenFromDialog(clear) {
    const input = $("#auth-token-input");
    const token = clear ? "" : String(input?.value || "").trim();
    if (token) {
      sessionStorage.setItem("aquapilot-token", token);
      writeSessionToken("");
    } else {
      sessionStorage.removeItem("aquapilot-token");
      writeSessionToken("");
    }
    const dialog = $("#auth-dialog");
    if (dialog && typeof dialog.close === "function") dialog.close();
    toast(token ? "Bearer Token 已保存到本会话，正在重新加载…" : "Bearer Token 已清除，正在重新加载…");
    setTimeout(() => location.reload(), 350);
  }

  /* ---------- local account login / register ---------- */
  function clearAccountError() {
    const el = $("#account-error");
    if (el) el.textContent = "";
  }

  function setAccountTab(tab) {
    if (tab === "register" && !state.registrationEnabled) tab = "login";
    const register = tab === "register";
    $("#account-login-form")?.classList.toggle("hidden", register);
    $("#account-register-form")?.classList.toggle("hidden", !register);
    const loginTab = $("#account-tab-login");
    const regTab = $("#account-tab-register");
    if (loginTab) {
      loginTab.classList.toggle("active", !register);
      loginTab.setAttribute("aria-selected", String(!register));
    }
    if (regTab) {
      regTab.classList.toggle("active", register);
      regTab.setAttribute("aria-selected", String(register));
    }
    clearAccountError();
    setTimeout(() => $(register ? "#register-username" : "#login-identifier")?.focus(), 20);
  }

  function openAccountDialog(tab = "login") {
    const dialog = $("#account-dialog");
    if (!dialog) return;
    const signedIn = Boolean(state.user && readSessionToken());
    const signedBox = $("#account-signed-in");
    const forms = $("#account-forms");
    const sub = $("#account-sub");
    if (signedBox) signedBox.classList.toggle("hidden", !signedIn);
    if (forms) forms.classList.toggle("hidden", signedIn);
    if (sub) sub.classList.toggle("hidden", signedIn);
    const title = $("#account-title");
    if (title) title.textContent = signedIn ? "我的账号" : "登录 / 注册";
    clearAccountError();
    if (signedIn) {
      if ($("#account-username")) $("#account-username").textContent = state.user.username;
      if ($("#account-email")) $("#account-email").textContent = state.user.email || "";
      setTimeout(() => $("#account-logout")?.focus(), 20);
    } else {
      const regTab = $("#account-tab-register");
      if (regTab) regTab.classList.toggle("hidden", !state.registrationEnabled);
      setAccountTab(tab === "register" && state.registrationEnabled ? "register" : "login");
    }
    if (dialog.open !== true) {
      if (typeof dialog.showModal === "function") dialog.showModal();
      else dialog.setAttribute("open", "");
    }
  }

  function closeAccountDialog() {
    const dialog = $("#account-dialog");
    if (dialog?.open && typeof dialog.close === "function") dialog.close();
    else dialog?.removeAttribute("open");
  }

  async function submitAccountAuth(mode) {
    if (state.accountBusy) return;
    clearAccountError();
    let payload;
    let submit;
    if (mode === "login") {
      const identifier = String($("#login-identifier")?.value || "").trim();
      const password = String($("#login-password")?.value || "");
      if (!identifier || !password) { clearAccountError(); $("#account-error").textContent = "请输入账号名/邮箱和密码。"; return; }
      payload = { identifier, password };
      submit = $("#login-submit");
    } else {
      if (!state.registrationEnabled) { $("#account-error").textContent = "当前站点暂未开放注册。"; return; }
      const username = String($("#register-username")?.value || "").trim();
      const email = String($("#register-email")?.value || "").trim();
      const password = String($("#register-password")?.value || "");
      if (username.length < 3 || username.length > 32 || /\s/.test(username)) { $("#account-error").textContent = "账号名需为 3–32 个字符且不含空格。"; return; }
      if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email)) { $("#account-error").textContent = "请输入有效的邮箱地址。"; return; }
      if (password.length < 8 || password.length > 128) { $("#account-error").textContent = "密码需为 8–128 个字符。"; return; }
      payload = { username, email, password };
      submit = $("#register-submit");
    }
    state.accountBusy = true;
    if (submit) submit.disabled = true;
    try {
      const response = await fetch(`/api/v1/auth/${mode}`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(payload),
      });
      const text = await response.text();
      let data = null;
      try { data = text ? JSON.parse(text) : null; } catch (_) { data = null; }
      if (!response.ok) {
        let message = data?.detail || data?.title || `请求失败（HTTP ${response.status}）`;
        if (Array.isArray(data?.errors) && data.errors.length) message = data.errors.map((e) => e.detail || e.field).join("；");
        if (data?.code === "INVALID_CREDENTIALS") message = data.detail || "账号名/邮箱或密码不正确";
        throw new Error(message);
      }
      if (!data || typeof data.token !== "string" || !data.token) throw new Error("服务端未返回登录令牌。");
      writeSessionToken(data.token);
      try { sessionStorage.removeItem("aquapilot-token"); } catch (_) {}
      closeAccountDialog();
      toast(mode === "register" ? "注册成功，已自动登录，正在进入工作台…" : "登录成功，正在进入工作台…");
      setTimeout(() => location.reload(), 300);
    } catch (error) {
      if ($("#account-error")) $("#account-error").textContent = `操作失败：${error.message}`;
    } finally {
      state.accountBusy = false;
      if (submit) submit.disabled = false;
    }
  }

  async function logoutAccount() {
    if (state.accountBusy) return;
    state.accountBusy = true;
    const button = $("#account-logout");
    if (button) button.disabled = true;
    try {
      await fetch("/api/v1/auth/logout", { method: "POST", headers: authHeaders() }).catch(() => null);
    } finally {
      writeSessionToken("");
      try { sessionStorage.removeItem("aquapilot-token"); } catch (_) {}
      state.accountBusy = false;
      if (button) button.disabled = false;
      closeAccountDialog();
      toast("已退出登录，当前为游客只读模式。");
      setTimeout(() => location.reload(), 250);
    }
  }

  let roleProbeBusy = false;
  let roleProbeSeen = false;

  async function refreshRole(options = {}) {
    if (roleProbeBusy) return;
    roleProbeBusy = true;
    try {
      const response = await fetch("/api/auth-required", { headers: authHeaders(), cache: "no-store" });
      if (!response.ok) throw new Error(`HTTP ${response.status}`);
      const info = await response.json();
      const previousRequired = state.authRequired;
      const previousRole = state.role;
      state.authRequired = info.required === true;
      state.accountsEnabled = info.accounts_enabled === true;
      state.registrationEnabled = info.registration_enabled === true;
      state.guestRead = info.guest_read === true;
      state.user = info.user || null;
      state.role = info.role || (state.authRequired ? null : "admin");
      const changed = previousRequired !== state.authRequired || previousRole !== state.role;
      const bannerText = $("#auth-banner-text");
      const bannerBtn = $("#auth-banner-btn");
      if (state.authRequired && !state.role) {
        if (bannerText) bannerText.textContent = "服务已启用访问令牌（Bearer Token），当前会话还没有填写有效 Token；数据读取与操作已锁定，填写后恢复。";
        if (bannerBtn) bannerBtn.textContent = "填写 Token";
        showAuthBanner();
      } else if (state.role === "guest") {
        if (bannerText) bannerText.textContent = "游客只读模式：可以浏览只读内容；登录或注册后即可运行实验、编排工艺与使用 AI 闭环。";
        if (bannerBtn) bannerBtn.textContent = "登录 / 注册";
        showAuthBanner();
      } else {
        hideAuthBanner();
      }
      applyRoleGates();
      if (changed && roleProbeSeen) {
        state.industrial.auditForbidden = false;
        if (options.announce) {
          if (!state.authRequired) toast("服务端已关闭鉴权，写操作恢复可用。");
          else if (state.role === "guest") toast("当前为游客只读模式；登录或注册后即可使用全部功能。", "warn");
          else if (!state.role) toast("令牌已失效或没有有效角色：已切到只读并禁用写操作；点右上角「Token」重新填写。", "warn");
          else toast(`权限已更新：${previousRole || "未填写"} → ${state.role}，按钮可用状态已同步。`);
        }
        if (state.tab === "industrial" && state.booted) loadIndustrial();
      }
      roleProbeSeen = true;
    } catch (_) {
      // 探针暂时连不上（服务重启或网络抖动）时保留上一次已知角色；
      // 下次窗口聚焦、回到前台或 60 秒轮询会重新探测。
      applyRoleGates();
    } finally {
      roleProbeBusy = false;
    }
  }

  async function checkAuth() {
    await refreshRole();
    roleProbeSeen = true;
  }

  async function loadDetail(id, refreshSamples = false) {
    const seq = ++state.detailSeq;
    if (state.activeId !== id) stopWatch();
    try {
      const detail = await api(`/api/v1/experiments/${id}`);
      if (seq !== state.detailSeq) return;
      if (state.activeId !== id) state.samples = [];
      state.activeId = id;
      state.exp = detail;
      markQueueActive(id);
      renderTelemetry();
      if (["succeeded", "failed", "cancelled"].includes(detail.status)) {
        stopWatch();
        if (detail.status === "succeeded" && (refreshSamples || !state.samples.length)) await loadSamples(id);
      } else {
        watch(id);
      }
    } catch (error) {
      if (seq !== state.detailSeq) return;
      toast(error.message, "error");
    }
  }

  async function loadSamples(id) {
    try {
      const text = await fetch(`/api/v1/experiments/${id}/samples.csv`, { headers: authHeaders() }).then((r) => {
        if (!r.ok) throw new Error(`samples ${r.status}`);
        return r.text();
      });
      if (state.activeId !== id) return;
      state.samples = parseCsv(text);
      renderChart();
    } catch (error) {
      if (state.activeId !== id) return;
      state.samples = [];
      renderChart();
      toast(`采样加载失败：${error.message}`, "warn");
    }
  }

  function parseCsv(text) {
    if (!text || !text.trim()) return [];
    // Use csvParseRows + explicit header mapping: d3.csvParse builds row objects via
    // new Function(), which the console's CSP (script-src without unsafe-eval) blocks.
    const matrix = d3.csvParseRows(text.replace(/^\uFEFF/, ""));
    if (!matrix.length) return [];
    const header = matrix[0].map((key) => String(key).trim());
    const rows = [];
    for (let i = 1; i < matrix.length; i += 1) {
      const cells = matrix[i];
      if (!cells.length || (cells.length === 1 && cells[0] === "")) continue;
      const row = {};
      for (let j = 0; j < header.length; j += 1) {
        const raw = cells[j];
        row[header[j]] = raw === "" || raw === undefined || raw === null ? null : Number(raw);
      }
      if (Number.isFinite(row.minute)) rows.push(row);
    }
    return rows;
  }

  function effluentOf(result) {
    if (!result) return {};
    return result.effluent || result.asm2d?.effluent || {};
  }

  function balanceOf(result) {
    if (!result) return null;
    return result.whole_balance || result.mass_balance || null;
  }

  const ALARM_LABELS = {
    EFFLUENT_COD_HIGH: "出水 COD 超标",
    EFFLUENT_BOD_HIGH: "出水 BOD5 超标",
    EFFLUENT_SS_HIGH: "出水 SS 超标",
    EFFLUENT_NH4_N_HIGH: "出水 NH₄-N 超标",
    EFFLUENT_TN_HIGH: "出水 TN 超标",
    EFFLUENT_TP_HIGH: "出水 TP 超标",
    EFFLUENT_PO4_P_HIGH: "出水 PO₄-P 超标",
    LOW_DO: "低溶解氧",
    MASS_BALANCE_OPEN: "三本账未闭合",
    NO_SAMPLES: "无采样点",
    SPARSE_SAMPLES: "采样点过稀",
    NONFINITE_SAMPLE: "采样含非有限值",
  };
  const EFFLUENT_METRIC_LABELS = {cod: "COD", bod: "BOD5", ss: "SS", nh4_n: "NH₄-N", tn: "TN", tp: "TP", po4_p: "PO₄-P"};

  function alarmLabel(alarm) {
    return ALARM_LABELS[alarm.code] || alarm.code || "告警";
  }

  function alarmMessage(alarm) {
    const metric = alarm.metric || "";
    const hasValue = finiteNumber(alarm.value);
    const hasLimit = finiteNumber(alarm.limit);
    if (alarm.scope === "effluent" && metric && hasValue && hasLimit) {
      return `${EFFLUENT_METRIC_LABELS[metric] || metric} ${fmt(alarm.value, 3)} mg/L 超过限值 ${fmt(alarm.limit, 1)} mg/L`;
    }
    if (alarm.code === "LOW_DO" && hasValue) return `最低溶解氧 ${fmt(alarm.value, 2)} mg/L 低于 1.0 mg/L`;
    if (alarm.code === "MASS_BALANCE_OPEN" && hasValue) return `全厂 COD/N/P 三本账未闭合（最大残差 ${fmt(alarm.value, 2)}%）`;
    if (alarm.code === "NO_SAMPLES") return "实验成功但没有采样点";
    if (alarm.code === "SPARSE_SAMPLES") return "只有一个采样点，无法形成日/周汇总";
    if (alarm.code === "NONFINITE_SAMPLE" && hasValue && hasLimit) return `采样含非有限值（${fmt(alarm.value, 0)}/${fmt(alarm.limit, 0)} 个有限点）`;
    return alarm.message || "";
  }

  function alarmExplain(alarm) {
    const sections = [
      ["证据", alarm.evidence || []],
      ["可能原因", alarm.possible_causes || []],
      ["建议动作", alarm.recommended_actions || []],
    ].filter(([, items]) => items.length);
    if (!sections.length) return "";
    return `<div class="alarm-explain">${sections
      .map(([label, items]) => `<b>${label}</b><ul>${items.map((item) => `<li>${esc(item)}</li>`).join("")}</ul>`)
      .join("")}</div>`;
  }

  function renderScorecard(analysis) {
    const el = $("#scorecard");
    if (!analysis || !analysis.scorecard) {
      const message = state.exp?.status === "succeeded" ? "分析不可用（结果或采样损坏）" : "等待实验";
      el.innerHTML = `<div class="score-label">出水评分</div><div class="score-meta">${message}</div>`;
      return;
    }
    const score = analysis.scorecard;
    const alarms = analysis.alarms || [];
    const grade = score.grade === "N/A" ? "过程模型" : score.grade;
    const pct = score.total ? Math.round(score.score) : 0;
    el.innerHTML = `
      <div class="score-head">
        <div><div class="score-label">出水评分</div><span class="score-grade">${esc(grade)}</span></div>
        <div class="score-meta">${score.total ? `${score.passed}/${score.total} 达标` : "无出水限值"}<br>${alarms.length} 个告警</div>
      </div>
      <div class="score-bar"><i style="width:${Math.max(0, Math.min(100, pct))}%"></i></div>
      ${alarms.length
        ? `<div class="alarm-list">${alarms.map((alarm) => {
          const explain = alarmExplain(alarm);
          const tag = `<span class="tag" title="原始代码：${esc(alarm.code)}">${esc(alarmLabel(alarm))}</span>`;
          const msg = esc(alarmMessage(alarm));
          return explain
            ? `<details class="alarm-item ${esc(alarm.severity)}" title="原始信息：${esc(alarm.message || "")}"><summary>${tag} · ${msg}</summary>${explain}</details>`
            : `<div class="alarm-item ${esc(alarm.severity)}" title="原始信息：${esc(alarm.message || "")}">${tag} · ${msg}</div>`;
        }).join("")}</div>`
        : `<div class="score-ok">${score.grade === "N/A" ? "过程模型不做出水合规评分；数据质量与过程告警见上。" : "无告警；出水指标在已检查限值内。"}</div>`}
    `;
  }

  function renderTelemetry() {
    const exp = state.exp;
    const status = exp?.status || "idle";
    const expName = $("#exp-display-name");
    if (expName) expName.textContent = exp ? (exp.name || "未命名实验") : "—";
    $("#exp-id").textContent = exp?.id || "尚未提交实验";
    $("#exp-id").title = exp?.spec_error ? `请求元数据损坏：${exp.spec_error}` : "";
    $("#exp-model").textContent = exp?.model ? modelLabel(exp.model) : "—";
    const pill = $("#exp-status");
    pill.className = `status-pill ${statusClass(status)}`;
    pill.dataset.status = status;
    pill.title = `原始状态：${status}`;
    pill.innerHTML = `<span class="dot"></span><span>${esc(statusLabel(status))}</span>`;
    const progress = Number.isFinite(exp?.progress) ? exp.progress : 0;
    $("#progress-bar").style.width = `${Math.max(0, Math.min(100, progress * 100))}%`;
    $("#progress-label").textContent = `${(progress * 100).toFixed(1)}%`;
    const canOperate = hasRole("operator");
    $("#cancel-exp").disabled = !canOperate || !exp || ["succeeded", "failed", "cancelled"].includes(status);
    $("#cancel-exp").title = canOperate ? "" : `当前角色 ${state.role || "未填写"} 只读，取消实验需要 operator`;
    $("#ai-explain").disabled = status !== "succeeded";
    $("#refresh-exp").disabled = !exp;
    const adoptBtn = $("#adopt-exp-config");
    if (adoptBtn) adoptBtn.disabled = !(exp?.spec?.config && exp?.spec?.model);
    const copyIdBtn = $("#copy-exp-id");
    if (copyIdBtn) copyIdBtn.disabled = !exp;
    const copySummaryBtn = $("#copy-exp-summary");
    if (copySummaryBtn) copySummaryBtn.disabled = !exp;
    const result = exp?.result;
    const effluent = effluentOf(result);
    const viewedModel = exp?.model || state.model;
    const viewedDuration = exp?.spec?.duration_min ?? state.durationMin;
    const metrics = [
      ["COD", effluent.cod, "mg/L", 50],
      ["NH₄-N", effluent.nh4_n, "mg/L", 5],
      ["TN", effluent.tn, "mg/L", 15],
      ...(viewedModel === "asm1" ? [] : [["TP", effluent.tp, "mg/L", 0.5]]),
      ["SS", effluent.ss, "mg/L", 10],
      ...(viewedModel === "asm1" ? [] : [["PO₄-P", effluent.po4_p, "mg/L", 0.5]]),
    ];
    const metricGrid = $("#metric-grid");
    metricGrid.classList.toggle("four", metrics.length === 4);
    metricGrid.innerHTML = metrics.map(([key, value, unit, limit]) => {
      const has = finiteNumber(value);
      const good = has && Number(value) <= limit;
      return `<div class="metric ${has ? (good ? "good" : "warn") : ""}"><div class="k">${key}</div><div class="v">${has ? fmt(value, key === "TP" ? 3 : 2) : "—"}<span class="u">${unit}</span></div></div>`;
    }).join("");
    const chartSelect = $("#chart-metric");
    if (chartSelect) {
      $$("#chart-metric option").forEach((option) => { option.disabled = viewedModel === "asm1" && ["tp", "po4"].includes(option.value); });
      if (viewedModel === "asm1" && ["tp", "po4"].includes(state.chartMetric)) {
        state.chartMetric = "cod";
        chartSelect.value = "cod";
      }
    }
    renderScorecard(exp?.analysis);
    const balance = balanceOf(result);
    if (balance && typeof balance === "object") {
      const rows = Object.entries(balance).filter(([, value]) => value && typeof value === "object").slice(0, 4).map(([key, value]) => {
        const residualValue = value.residual ?? value.residual_fraction;
        const residual = finiteNumber(residualValue) ? Number(residualValue) : NaN;
        const pct = Number.isFinite(residual) ? (Math.abs(residual) * 100).toFixed(2) : "—";
        return `<div class="balance-row"><span>${esc(key.toUpperCase())}</span><span class="mono">${pct}%</span><span class="bar"><i style="width:${Math.min(100, Number.isFinite(residual) ? Math.abs(residual) * 100 : 0)}%"></i></span></div>`;
      }).join("");
      $("#balance").innerHTML = rows || `<div class="balance-row"><span>三本账</span><span class="mono">已记录</span></div>`;
      $("#balance-hint").textContent = viewedDuration >= 43200
        ? "三本账按 30 d 闭环验收；这里显示各边界库存的相对残差。"
        : "短时实验的三本账会随初始场/库存变化；30 d 闭环才是验收口径，当前残差不要当作失败。";
    } else {
      $("#balance").innerHTML = `<div class="balance-row"><span>三本账</span><span class="mono faint">等待结果</span></div>`;
      $("#balance-hint").textContent = (viewedModel === "asm2d" || viewedModel === "asm2d-adm1-loop")
        ? "ASM2d 整厂与回流闭环在实验结束后输出 COD/N/P 边界残差；30 d 才按闭环验收。"
        : "当前模型没有整厂三本账；ASM2d 整厂与回流闭环会输出 COD/N/P 边界残差。";
    }
    const links = [];
    if (exp && status === "succeeded") {
      const base = `/api/v1/experiments/${encodeURIComponent(exp.id)}`;
      links.push(`<button class="btn" data-download="${base}/samples.csv" data-filename="experiment-${esc(exp.id)}-samples.csv">采样 CSV</button>`);
      links.push(`<button class="btn" data-download="${base}/daily.csv" data-filename="experiment-${esc(exp.id)}-daily.csv">日汇总</button>`);
      links.push(`<button class="btn" data-download="${base}/weekly.csv" data-filename="experiment-${esc(exp.id)}-weekly.csv">周汇总</button>`);
      links.push(`<button class="btn" data-download="${base}/report.md" data-filename="experiment-${esc(exp.id)}-report.md">下载报告</button>`);
    }
    $("#download-links").innerHTML = links.join("");
    renderChart();
    renderStageTag();
  }

  function renderChart() {
    const wrap = $("#chart-wrap");
    if (!state.samples.length) {
      wrap.innerHTML = `<div class="chart-empty">实验成功后显示采样序列</div>`;
      return;
    }
    const keyMap = {cod: "cod_mg_l", nh4: "nh4_n_mg_l", tn: "tn_mg_l", tp: "tp_mg_l", ss: "ss_mg_l", po4: "po4_p_mg_l"};
    const key = keyMap[state.chartMetric] || "cod_mg_l";
    const points = state.samples.map((row) => ({x: row.minute, y: row[key]})).filter((p) => Number.isFinite(p.x) && Number.isFinite(p.y));
    if (!points.length) { wrap.innerHTML = `<div class="chart-empty">该指标没有采样值</div>`; return; }
    const w = 640, h = 190, left = 44, right = 14, top = 16, bottom = 28;
    const minX = points[0].x, maxX = points[points.length - 1].x || minX + 1;
    const minY = Math.min(0, ...points.map((p) => p.y));
    const maxY = Math.max(...points.map((p) => p.y), minY + 1);
    const sx = (x) => left + (x - minX) / Math.max(1, maxX - minX) * (w - left - right);
    const sy = (y) => top + (1 - (y - minY) / Math.max(1, maxY - minY)) * (h - top - bottom);
    const path = points.map((p, i) => `${i ? "L" : "M"}${sx(p.x).toFixed(1)},${sy(p.y).toFixed(1)}`).join(" ");
    const area = `${path} L${sx(points[points.length - 1].x).toFixed(1)},${h - bottom} L${sx(points[0].x).toFixed(1)},${h - bottom} Z`;
    const grid = [0, .25, .5, .75, 1].map((t) => {
      const y = top + t * (h - top - bottom);
      const value = maxY - t * (maxY - minY);
      return `<line x1="${left}" y1="${y}" x2="${w - right}" y2="${y}" stroke="#e7ede4"/><text x="${left - 6}" y="${y + 3}" text-anchor="end" font-size="9" fill="#96a29b" font-family="monospace">${fmt(value, 1)}</text>`;
    }).join("");
    const metricLabel = ($("#chart-metric option:checked")?.textContent || state.chartMetric).trim();
    wrap.innerHTML = `<svg viewBox="0 0 ${w} ${h}" role="img" aria-label="${esc(metricLabel)} 出水趋势">
      <defs><linearGradient id="areaGrad" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#14b8a6" stop-opacity=".18"/><stop offset="1" stop-color="#14b8a6" stop-opacity="0"/></linearGradient></defs>
      ${grid}<path d="${area}" fill="url(#areaGrad)"/><path d="${path}" fill="none" stroke="#0f766e" stroke-width="1.6"/>
      <circle cx="${sx(points[points.length - 1].x).toFixed(1)}" cy="${sy(points[points.length - 1].y).toFixed(1)}" r="3" fill="#0f766e"/>
      <text x="${left}" y="${h - 8}" font-size="9" fill="#96a29b" font-family="monospace">${fmt(minX, 0)} min</text>
      <text x="${w - right}" y="${h - 8}" text-anchor="end" font-size="9" fill="#96a29b" font-family="monospace">${fmt(maxX, 0)} min</text>
    </svg>`;
  }

  async function refreshQueue() {
    if (!hasRole("viewer")) {
      $("#queue-tag").textContent = "需要 Token";
      $("#queue-list").innerHTML = `<div class="empty">需要 Bearer Token<small>点右上角「Token」或顶部横幅里的「填写 Token」</small></div>`;
      return;
    }
    try {
      const data = await api("/api/v1/experiments?limit=12");
      const items = data.items || [];
      state.lastQueueId = items[0]?.id || null;
      if (state.tab === "results" && !state.activeId && !state.autoLoadTried && state.lastQueueId) { state.autoLoadTried = true; loadDetail(state.lastQueueId, true); }
      $("#queue-tag").textContent = `${items.length} 个`;
      if (!items.length) { $("#queue-list").innerHTML = `<div class="empty">还没有实验<small>去“运行实验”点一下“启动实验”</small></div>`; return; }
      $("#queue-list").innerHTML = items.map((item) => `
        <div class="queue-item ${item.id === state.activeId ? "active" : ""}" data-id="${esc(item.id)}">
          <span class="status-pill ${statusClass(item.status)}" data-status="${esc(item.status)}" title="原始状态：${esc(item.status)}"><span class="dot"></span><span>${esc(statusLabel(item.status))}</span></span>
          <span class="q-name" title="${esc(item.name || item.id)}">${esc(item.name || item.id)}</span>
          <span class="q-time">${new Date(item.created_at * 1000).toLocaleTimeString("zh-CN", {hour: "2-digit", minute: "2-digit"})}</span>
        </div>`).join("");
      $$("#queue-list .queue-item").forEach((node) => node.addEventListener("click", () => {
        switchTab("results", {skipAutoLoad: true});
        loadDetail(node.dataset.id, true);
      }));
    } catch (error) {
      const needToken = error.problem && error.problem.status === 401;
      const offline = !error.problem;
      $("#queue-tag").textContent = needToken ? "需要 Token" : offline ? "离线" : "—";
      $("#queue-list").innerHTML = needToken
        ? `<div class="empty">需要 Bearer Token<small>点右上角「Token」或顶部横幅里的「填写 Token」</small></div>`
        : offline
          ? `<div class="empty">服务暂时连不上<small>可能正在重启或网络抖动；恢复后会自动刷新</small></div>`
          : `<div class="empty">队列不可用<small>${esc(error.message)}</small></div>`;
    }
  }

  async function refreshStudies() {
    if (!hasRole("viewer")) {
      $("#study-tag").textContent = "需要 Token";
      $("#study-list").innerHTML = `<div class="empty">需要 Bearer Token<small>填写 Token 后查看批量研究</small></div>`;
      return;
    }
    try {
      const data = await api("/api/v1/studies?limit=5");
      const items = data.items || [];
      $("#study-tag").textContent = `${items.length} 个`;
      if (!items.length) {
        $("#study-list").innerHTML = `<div class="empty">还没有研究<small>在上方「新建研究」里创建，或通过 API / MCP 创建</small></div>`;
        return;
      }
      $("#study-list").innerHTML = items.map((item) => {
        const aggregate = item.aggregate || {};
        const status = aggregate.status || item.status;
        return `<div class="queue-item ${item.id === state.studyId ? "active" : ""}" data-study="${esc(item.id)}">
          <span class="status-pill ${statusClass(status)}" data-status="${esc(status)}" title="原始状态：${esc(status)}"><span class="dot"></span><span>${esc(statusLabel(status))}</span></span>
          <span class="q-name" title="${esc(item.name || item.id)}">${esc(item.name || item.id)}</span>
          <span class="q-time">${esc(aggregate.progressPercent ?? 0)}%</span>
        </div>`;
      }).join("");
      $$("#study-list .queue-item").forEach((node) => node.addEventListener("click", () => loadStudy(node.dataset.study)));
      if (state.studyId && state.tab === "studies") await loadStudy(state.studyId, true);
    } catch (error) {
      const needToken = error.problem && error.problem.status === 401;
      const offline = !error.problem;
      $("#study-tag").textContent = needToken ? "需要 Token" : offline ? "离线" : "—";
      $("#study-list").innerHTML = needToken
        ? `<div class="empty">需要 Bearer Token<small>点右上角「Token」或顶部横幅里的「填写 Token」</small></div>`
        : offline
          ? `<div class="empty">服务暂时连不上<small>可能正在重启或网络抖动；恢复后会自动刷新</small></div>`
          : `<div class="empty">研究队列不可用<small>${esc(error.message)}</small></div>`;
    }
  }

  const STUDY_OBJECTIVES = [
    {metric: "effluent.cod", label: "出水 COD", unit: "mg/L", recommended: "min"},
    {metric: "effluent.ss", label: "出水 SS", unit: "mg/L", recommended: "min"},
    {metric: "effluent.nh4_n", label: "出水 NH₄-N", unit: "mg/L", recommended: "min"},
    {metric: "effluent.tn", label: "出水 TN", unit: "mg/L", recommended: "min"},
    {metric: "effluent.tp", label: "出水 TP", unit: "mg/L", recommended: "min"},
    {metric: "max_balance_residual_pct", label: "最大平衡残差", unit: "%", recommended: "min"},
    {metric: "score", label: "综合评分", unit: "分", recommended: "max"},
    {metric: "passed", label: "达标判定", unit: "", recommended: "max"},
  ];
  const MAX_STUDY_OBJECTIVES = 4;

  function objectiveDef(metric) {
    return STUDY_OBJECTIVES.find((item) => item.metric === metric) || null;
  }

  function objectiveLabel(metric) {
    return objectiveDef(metric)?.label || String(metric || "");
  }

  function objectiveMetricMean(variant, metric) {
    const key = String(metric || "").replace(/\./g, "_");
    const mean = variant?.metrics?.[key]?.mean;
    return finiteNumber(mean) ? mean : null;
  }

  function objectiveValueText(metric, value) {
    if (!finiteNumber(value)) return "—";
    const def = objectiveDef(metric);
    if (metric === "passed") return value >= 0.5 ? "达标" : "未达标";
    const unit = def?.unit || "";
    if (unit === "分") return `${fmt(value, 1)} 分`;
    if (unit === "%") return `${fmt(value, 1)}%`;
    return `${fmt(value, 1)}${unit ? ` ${unit}` : ""}`;
  }

  let studyCancelArmId = null;
  let studyCancelArmTimer = null;

  function studyIsActive(status) {
    return ["queued", "running", "cancelling"].includes(status);
  }

  async function cancelStudy(id, button) {
    if (state.studyCancelling) return;
    if (!hasRole("operator")) { toast("当前令牌没有取消研究的权限（需要 operator）。", "warn"); return; }
    state.studyCancelling = true;
    if (button) { button.disabled = true; button.textContent = "取消中…"; }
    try {
      const result = await api(`/api/v1/studies/${encodeURIComponent(id)}/cancel`, {method: "POST"});
      const summary = result.cancel || {};
      toast(`已请求取消研究：${summary.cancelled ?? 0} 个立即取消、${summary.cancel_requested ?? 0} 个运行中等待停下、${summary.already_terminal ?? 0} 个已经结束。`);
      await refreshStudies();
      await loadStudy(id, true);
    } catch (error) {
      toast(`取消研究失败：${error.message}`, "error");
    } finally {
      state.studyCancelling = false;
      applyRoleGates();
    }
  }

  function armStudyCancel(id, button) {
    if (!hasRole("operator")) { toast("当前令牌没有取消研究的权限（需要 operator）。", "warn"); return; }
    if (studyCancelArmId === id) {
      clearTimeout(studyCancelArmTimer);
      studyCancelArmId = null;
      cancelStudy(id, button);
      return;
    }
    studyCancelArmId = id;
    clearTimeout(studyCancelArmTimer);
    if (button) { button.textContent = "再点一次确认取消"; button.classList.add("armed"); }
    studyCancelArmTimer = setTimeout(() => {
      studyCancelArmId = null;
      if (state.studyId === id && state.tab === "studies") loadStudy(id, true);
    }, 5000);
    toast("再点一次「取消研究」确认；运行中的子实验会在下一个检查点停下。", "warn");
  }

  async function loadStudy(id, quiet = false) {
    const seq = ++state.studySeq;
    try {
      const data = await api(`/api/v1/studies/${encodeURIComponent(id)}`);
      // Ignore stale responses: e.g. refreshStudies() started loading the
      // previously selected study, then the user created/selected another one.
      if (seq !== state.studySeq) return;
      state.studyDetail = data;
      state.studyDetailId = data.id;
      const aggregate = data.aggregate || {};
      const status = aggregate.status || data.status;
      const armed = studyCancelArmId === data.id;
      const objectives = Array.isArray(aggregate.objectives) ? aggregate.objectives : [];
      const rawVariants = Array.isArray(aggregate.variants) ? aggregate.variants : [];
      const ranked = objectives.length && Array.isArray(aggregate.ranking) && aggregate.ranking.length ? aggregate.ranking : rawVariants;
      const variantChips = ranked.slice(0, 6).map((variant, index) => {
        const score = variant.metrics?.score?.mean;
        const cod = variant.metrics?.effluent_cod?.mean;
        if (objectives.length) {
          const parts = objectives.map((objective) => `${esc(objectiveLabel(objective.metric))} ${esc(objectiveValueText(objective.metric, objectiveMetricMean(variant, objective.metric)))}`).join(" · ");
          return `<span>#${index + 1} ${esc(variant.variant)} · ${parts}</span>`;
        }
        return `<span>${esc(variant.variant)} · n=${esc(variant.replicates)}${finiteNumber(score) ? ` · 分 ${fmt(score, 1)}` : ""}${finiteNumber(cod) ? ` · COD ${fmt(cod, 1)}` : ""}</span>`;
      }).join("");
      const moreChip = ranked.length > 6 ? `<span>还有 ${ranked.length - 6} 个，完整排名见报告</span>` : "";
      const objectivesLine = objectives.length
        ? `<div class="study-objectives-line"><strong>目标</strong>${objectives.map((objective, index) => `<span>${index + 1}. ${esc(objectiveLabel(objective.metric))} · ${objective.direction === "max" ? "越大越好" : "越小越好"}</span>`).join("")}</div>`
        : `<div class="study-objectives-line muted">未设优化目标：按综合评分看；加目标后会给出排名与 Pareto 前沿。</div>`;
      const pareto = Array.isArray(aggregate.pareto) ? aggregate.pareto : [];
      const frontierLine = objectives.length
        ? `<div class="study-objectives-line"><strong>Pareto 前沿</strong>${pareto.length
            ? pareto.map((variant) => `<span>${esc(variant.variant)}</span>`).join("")
            : `<span>${rawVariants.length ? "目标指标未齐全，等子实验完成或调整目标" : "等待子实验"}</span>`}</div>`
        : "";
      const best = aggregate.best?.variant;
      const cancelButton = studyIsActive(status)
        ? `<button class="btn danger${armed ? " armed" : ""}" id="study-cancel" data-study-cancel="${esc(data.id)}" type="button">${armed ? "再点一次确认取消" : "取消研究"}</button>`
        : "";
      $("#study-detail").innerHTML = `<div class="study-head"><strong>${esc(data.name)}</strong><span class="status-pill ${statusClass(status)}" data-status="${esc(status)}" title="原始状态：${esc(status)}"><span class="dot"></span><span>${esc(statusLabel(status))}</span></span></div>
        <div class="study-metrics"><span>${esc(aggregate.total ?? 0)} 子实验</span><span>完成 ${esc(aggregate.completed ?? 0)}</span><span>失败 ${esc(aggregate.failed ?? 0)}</span><span>进度 ${esc(aggregate.progressPercent ?? 0)}%</span>${best ? `<span>最优 ${esc(best)}</span>` : ""}</div>
        ${objectivesLine}
        ${variantChips ? `<div class="study-metrics">${variantChips}${moreChip}</div>` : ""}
        ${frontierLine}
        <div class="study-actions">${cancelButton}<button class="btn" data-download="${data.links.report}" data-filename="study-${esc(data.id)}-report.md">下载研究报告</button><button class="btn ghost" id="study-close" type="button">收起</button></div>`;
      $("#study-detail").classList.remove("hidden");
      $("#study-empty")?.classList.add("hidden");
      state.studyId = id;
      $$("#study-list .queue-item").forEach((node) => node.classList.toggle("active", node.dataset.study === id));
      $("#study-close")?.addEventListener("click", () => {
        state.studySeq += 1;
        $("#study-detail").classList.add("hidden");
        $("#study-empty")?.classList.remove("hidden");
        state.studyId = null;
        $$("#study-list .queue-item").forEach((node) => node.classList.remove("active"));
      });
      applyRoleGates();
    } catch (error) {
      if (seq === state.studySeq && !quiet) toast(`研究详情失败：${error.message}`, "error");
    }
  }

  const STUDY_CONTROLS = [
    {key: "do_setpoint", label: "好氧 DO · mg/L", step: "0.1"},
    {key: "internal_recirc", label: "内回流比 · ×Q", step: "0.1"},
    {key: "ras_ratio", label: "RAS 比 · ×Q", step: "0.1"},
    {key: "was_ratio", label: "WAS 比 · ×Q", step: "0.05"},
    {key: "pac_dose", label: "PAC 投加 · mg/L", step: "1"},
  ];

  function defaultStudyName() {
    const d = new Date();
    const p = (n) => String(n).padStart(2, "0");
    return `${modelLabel(state.model)} 多参数对比 ${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}`;
  }

  function variantRowHtml(name = "", values = {}) {
    const cells = STUDY_CONTROLS.map((control) => `<label class="variant-cell"><span>${esc(control.label)}</span><input class="control mono" type="number" step="${control.step}" min="0" data-control="${control.key}" placeholder="沿用" value="${esc(values[control.key] ?? "")}" title="${esc(control.label)}，留空沿用基准"></label>`).join("");
    return `<div class="variant-row">
      <label class="variant-cell name"><span>变体名</span><input class="control" data-variant-name maxlength="48" autocomplete="off" placeholder="如 do-1.5" value="${esc(name)}"></label>
      ${cells}
      <button class="btn ghost variant-del" type="button" data-variant-del title="删除这个变体" aria-label="删除这个变体">×</button>
    </div>`;
  }

  function addVariantRow(name = "", values = {}) {
    $("#study-variants").insertAdjacentHTML("beforeend", variantRowHtml(name, values));
  }

  function objectiveRowHtml(metric, direction) {
    const def = objectiveDef(metric) || STUDY_OBJECTIVES[0];
    const dir = direction === "max" || direction === "min" ? direction : def.recommended;
    const options = STUDY_OBJECTIVES.map((item) => `<option value="${item.metric}"${item.metric === def.metric ? " selected" : ""}>${esc(item.label)}</option>`).join("");
    return `<div class="objective-row">
      <label class="variant-cell objective-cell"><span>指标</span><select class="control" data-objective-metric>${options}</select></label>
      <label class="variant-cell objective-cell"><span>方向</span><select class="control" data-objective-direction><option value="min"${dir === "min" ? " selected" : ""}>越小越好（min）</option><option value="max"${dir === "max" ? " selected" : ""}>越大越好（max）</option></select></label>
      <button class="btn ghost variant-del" type="button" data-objective-del title="删除这个优化目标" aria-label="删除这个优化目标">×</button>
    </div>`;
  }

  function syncObjectiveEmpty() {
    const empty = $("#study-objective-empty");
    if (empty) empty.classList.toggle("hidden", $$("#study-objectives .objective-row").length > 0);
  }

  function addObjectiveRow(metric = "", direction = "") {
    const rows = $$("#study-objectives .objective-row");
    if (rows.length >= MAX_STUDY_OBJECTIVES) { toast("优化目标最多 4 个；先删掉一个再加。", "warn"); return; }
    const used = new Set(rows.map((row) => row.querySelector("[data-objective-metric]")?.value));
    const next = metric && objectiveDef(metric) ? metric : (STUDY_OBJECTIVES.find((item) => !used.has(item.metric))?.metric || STUDY_OBJECTIVES[0].metric);
    $("#study-objectives").insertAdjacentHTML("beforeend", objectiveRowHtml(next, direction));
    syncObjectiveEmpty();
  }

  const STUDY_DRAFT_KEY = "aquapilot-study-draft-v1";

  function collectStudyDraft() {
    const variants = $$("#study-variants .variant-row").map((row) => {
      const values = {};
      row.querySelectorAll("[data-control]").forEach((input) => {
        const raw = input.value.trim();
        if (raw !== "") values[input.dataset.control] = raw;
      });
      return {name: row.querySelector("[data-variant-name]")?.value || "", values};
    });
    const objectives = $$("#study-objectives .objective-row").map((row) => ({
      metric: row.querySelector("[data-objective-metric]")?.value || "effluent.cod",
      direction: row.querySelector("[data-objective-direction]")?.value === "max" ? "max" : "min",
    }));
    return {
      name: $("#study-name").value || "",
      replicates: $("#study-replicates").value || "1",
      basePresetId: $("#study-base-preset")?.value || "",
      durationDays: $("#study-duration-days")?.value || "",
      variants,
      objectives,
    };
  }

  function saveStudyDraft() {
    try {
      sessionStorage.setItem(STUDY_DRAFT_KEY, JSON.stringify(collectStudyDraft()));
      if ($("#study-draft-state")) $("#study-draft-state").textContent = "草稿已保存在本标签页";
    } catch (_) {}
  }

  function readStudyDraft() {
    try {
      const raw = sessionStorage.getItem(STUDY_DRAFT_KEY);
      if (!raw) return null;
      const draft = JSON.parse(raw);
      return draft && typeof draft === "object" ? draft : null;
    } catch (_) { return null; }
  }

  function clearStudyDraft() {
    try { sessionStorage.removeItem(STUDY_DRAFT_KEY); } catch (_) {}
  }

  function studyDefaultsForModel(model) {
    if (model === "asm2d-adm1-loop") return {durationMin: 43200, dtMin: 1, sampleEveryMin: 360, sludgeDays: 30, sludgeDtDays: 0.002};
    if (isDaysModel(model)) return {durationMin: model === "adm1" ? 14400 : 28800, dtMin: 1, sampleEveryMin: 360, sludgeDays: 30, sludgeDtDays: 0.002};
    const short = model === "asm1" || isParallelModel(model);
    return {durationMin: short ? 1440 : 43200, dtMin: 1, sampleEveryMin: short ? 60 : 360, sludgeDays: 30, sludgeDtDays: 0.002};
  }

  function studyDaysValue(minutes) {
    const days = (Number(minutes) || 0) / 1440;
    return String(Math.max(0.1, Number(days.toFixed(1))));
  }

  function selectedStudyPreset() {
    const id = $("#study-base-preset")?.value || "";
    return (state.presets || []).find((item) => item.id === id) || null;
  }

  function studyBaseRuntime() {
    const preset = selectedStudyPreset();
    if (preset) {
      const defaults = studyDefaultsForModel(preset.model);
      let config = clone(preset.config);
      if (preset.model === "asm2d-adm1-loop" && config && !config.plant) config = {plant: config};
      return {preset, model: preset.model, config, ...defaults};
    }
    const base = requestBody();
    return {preset: null, model: base.model, config: base.config, durationMin: base.duration_min, dtMin: base.dt_min, sampleEveryMin: base.sample_every_min, sludgeDays: base.sludge_days, sludgeDtDays: base.sludge_dt_days};
  }

  function syncStudyBaseOptions() {
    const select = $("#study-base-preset");
    if (!select) return;
    const previous = select.value;
    const presets = state.presets || [];
    const runPreset = presets.find((item) => item.id === state.presetId);
    const runLabel = runPreset ? runPreset.label : modelLabel(state.model);
    select.innerHTML = `<option value="">沿用运行实验配置（${esc(runLabel)}）</option>` + presets.map((preset) => `<option value="${esc(preset.id)}">${esc(preset.label)} · ${esc(modelLabel(preset.model))}</option>`).join("");
    select.value = previous && presets.some((item) => item.id === previous) ? previous : "";
    select.title = select.options[select.selectedIndex]?.textContent || "";
  }

  function updateStudyBaseHint() {
    if (!state.config && !selectedStudyPreset()) return;
    try {
      const base = studyBaseRuntime();
      const daysRaw = Number($("#study-duration-days")?.value);
      const durationMin = Number.isFinite(daysRaw) && daysRaw > 0 ? daysRaw * 1440 : base.durationMin;
      const duration = `${Number((durationMin / 1440).toFixed(2))} 天`;
      const dt = isDaysModel(base.model) ? `${base.sludgeDtDays} 天` : `${base.dtMin} 分钟`;
      $("#study-base-tag").textContent = base.preset ? base.preset.label : `沿用运行实验 · ${modelLabel(base.model)}`;
      $("#study-base-hint").textContent = `${modelLabel(base.model)} · 时长 ${duration} · 步长 ${dt} · 每 ${fmt(base.sampleEveryMin, 0)} 分钟采样。在这里换基准或时长不会改动「运行实验」里的配置。`;
    } catch (_) {}
  }

  function syncStudyDurationFromBase(force = false) {
    const input = $("#study-duration-days");
    if (!input) return;
    if (force || !input.value || !(Number(input.value) > 0)) {
      try { input.value = studyDaysValue(studyBaseRuntime().durationMin); } catch (_) {}
    }
    updateStudyBaseHint();
  }

  function resetStudyForm() {
    $("#study-variants").innerHTML = "";
    $("#study-objectives").innerHTML = "";
    addVariantRow("do-1.5", {do_setpoint: 1.5});
    addVariantRow("do-2.5", {do_setpoint: 2.5});
    addVariantRow("do-3.5", {do_setpoint: 3.5});
    $("#study-name").value = defaultStudyName();
    $("#study-replicates").value = "1";
    const baseSelect = $("#study-base-preset");
    if (baseSelect) baseSelect.value = "";
    syncStudyDurationFromBase(true);
    syncObjectiveEmpty();
    if ($("#study-draft-state")) $("#study-draft-state").textContent = "已创建，表单已重置";
  }

  function renderStudyBase() {
    // 第一次进「批量研究」时优先恢复本标签页草稿，没有草稿再预填三行 DO 梯度；
    // 之后保留用户已填的内容不动。
    let draft = null;
    const fresh = !$("#study-variants").children.length;
    if (fresh) {
      draft = readStudyDraft();
      if (draft && Array.isArray(draft.variants) && draft.variants.length) {
        draft.variants.slice(0, 12).forEach((item) => {
          addVariantRow(typeof item?.name === "string" ? item.name : "", item?.values && typeof item.values === "object" ? item.values : {});
        });
      } else {
        addVariantRow("do-1.5", {do_setpoint: 1.5});
        addVariantRow("do-2.5", {do_setpoint: 2.5});
        addVariantRow("do-3.5", {do_setpoint: 3.5});
      }
      if (!$("#study-name").value) {
        const draftName = draft && typeof draft.name === "string" ? draft.name.trim().slice(0, 96) : "";
        $("#study-name").value = draftName || defaultStudyName();
      }
      if (draft && ["1", "2", "3"].includes(String(draft.replicates))) $("#study-replicates").value = String(draft.replicates);
      if (draft && Array.isArray(draft.objectives)) {
        draft.objectives.slice(0, MAX_STUDY_OBJECTIVES).forEach((objective) => {
          const metric = objectiveDef(objective?.metric) ? objective.metric : "effluent.cod";
          addObjectiveRow(metric, objective?.direction === "max" ? "max" : objective?.direction === "min" ? "min" : "");
        });
      }
      syncObjectiveEmpty();
      if (draft) $("#study-draft-state").textContent = "已恢复上次草稿（本标签页）";
    }
    syncStudyBaseOptions();
    const baseSelect = $("#study-base-preset");
    const durationInput = $("#study-duration-days");
    if (fresh && draft && typeof draft.basePresetId === "string") {
      if (draft.basePresetId === "" || (state.presets || []).some((item) => item.id === draft.basePresetId)) {
        if (baseSelect) baseSelect.value = draft.basePresetId;
      }
    }
    if (durationInput) {
      const draftDays = fresh && draft && draft.durationDays !== "" ? Number(draft.durationDays) : NaN;
      if (Number.isFinite(draftDays) && draftDays > 0) {
        durationInput.value = studyDaysValue(draftDays * 1440);
      } else if (fresh || !(Number(durationInput.value) > 0)) {
        syncStudyDurationFromBase(true);
      }
    }
    updateStudyBaseHint();
    applyRoleGates();
  }

  async function createStudy() {
    if (state.studyBusy) return;
    if (!hasRole("operator")) { toast("当前令牌没有创建研究的权限（需要 operator）。", "warn"); return; }
    if (!state.config && !selectedStudyPreset()) { toast("预设还在加载，稍等一下再创建。", "warn"); return; }
    let base = null;
    try { base = studyBaseRuntime(); } catch (error) { toast(error.message || "基准配置还没准备好。", "warn"); return; }
    const durationDays = Number($("#study-duration-days")?.value);
    if (!(Number.isFinite(durationDays) && durationDays > 0)) { toast("研究时长要填大于 0 的天数（比如 1 或 2.5）。", "warn"); $("#study-duration-days")?.focus(); return; }
    if (durationDays > 365) { toast("研究时长最多 365 天；更长的周期请拆成多个研究。", "warn"); $("#study-duration-days")?.focus(); return; }
    const durationMin = Math.max(1, Math.round(durationDays * 1440));
    const name = ($("#study-name").value || "").trim();
    if (!name) { toast("先给研究起个名字。", "warn"); $("#study-name").focus(); return; }
    const variants = [];
    let problem = "";
    $$("#study-variants .variant-row").forEach((row, index) => {
      const vname = (row.querySelector("[data-variant-name]")?.value || "").trim();
      const controls = {};
      row.querySelectorAll("[data-control]").forEach((input) => {
        const raw = input.value.trim();
        if (!raw) return;
        const value = Number(raw);
        if (!Number.isFinite(value)) { problem = problem || `第 ${index + 1} 行「${input.title}」不是有效数值。`; return; }
        controls[input.dataset.control] = value;
      });
      if (!vname && !Object.keys(controls).length) return; // 空行直接忽略
      if (!vname) { problem = problem || `第 ${index + 1} 行填了参数但没写变体名。`; return; }
      if (!Object.keys(controls).length) { problem = problem || `变体「${vname}」至少填一个参数（或删掉这一行）。`; return; }
      variants.push({name: vname, controls});
    });
    if (!problem && !variants.length) problem = "至少填一个变体（变体名 + 一个参数）。";
    if (!problem && new Set(variants.map((item) => item.name)).size !== variants.length) problem = "变体名不能重复。";
    const objectives = [];
    let objectiveProblem = "";
    $$("#study-objectives .objective-row").forEach((row, index) => {
      const metric = row.querySelector("[data-objective-metric]")?.value || "";
      const direction = row.querySelector("[data-objective-direction]")?.value === "max" ? "max" : "min";
      if (!objectiveDef(metric)) { objectiveProblem = objectiveProblem || `第 ${index + 1} 个优化目标的指标无效。`; return; }
      if (objectives.some((item) => item.metric === metric)) { objectiveProblem = objectiveProblem || `优化目标里「${objectiveLabel(metric)}」重复了，换一个指标或删掉一行。`; return; }
      objectives.push({metric, direction});
    });
    if (!problem && objectiveProblem) problem = objectiveProblem;
    if (!problem && objectives.length > MAX_STUDY_OBJECTIVES) problem = `优化目标最多 ${MAX_STUDY_OBJECTIVES} 个；先删掉多余的行。`;
    if (problem) { toast(problem, "warn"); return; }
    const replicates = Math.max(1, Math.min(3, Number($("#study-replicates").value) || 1));
    const payload = {
      name,
      base: {
        model: base.model,
        config: base.config,
        duration_min: durationMin,
        dt_min: base.dtMin,
        sample_every_min: base.sampleEveryMin,
        sludge_days: base.sludgeDays,
        sludge_dt_days: base.sludgeDtDays,
      },
      variants,
      replicates,
      ...(objectives.length ? {objectives} : {}),
    };
    const button = $("#study-create-btn");
    state.studyBusy = true;
    button.disabled = true;
    button.textContent = "创建中…";
    try {
      const result = await api("/api/v1/studies", {
        method: "POST",
        headers: {"Idempotency-Key": `ui-study-${crypto.randomUUID ? crypto.randomUUID() : Date.now()}`},
        body: JSON.stringify(payload),
      });
      await refreshStudies();
      await loadStudy(result.id);
      clearStudyDraft();
      resetStudyForm();
      toast(`研究已入队：${variants.length} 个变体 × ${replicates} 次 = ${variants.length * replicates} 个子实验 · 基准 ${base.preset ? base.preset.label : modelLabel(base.model)} · ${Number((durationMin / 1440).toFixed(2))} 天${objectives.length ? `，按 ${objectives.length} 个目标排名` : ""}。`);
    } catch (error) {
      toast(`创建研究失败：${error.message}`, "error");
    } finally {
      state.studyBusy = false;
      button.textContent = "创建批量研究";
      button.disabled = !hasRole("operator");
    }
  }

  async function pollHealth() {
    try {
      const health = await api("/api/health");
      const degraded = health.ok === false;
      $("#svc-dot").className = degraded ? "dot bad" : "dot";
      $("#svc-label").textContent = degraded ? "服务降级" : "服务正常";
      const healthReason = health.queue?.error || health.watchdog?.warning || health.watchdog?.error || "";
      $("#svc-label").title = degraded && healthReason ? String(healthReason) : "";
      $("#svc-version").textContent = health.version ? `v${health.version}` : "v—";
      const q = health.queue || {};
      $("#queue-chip").textContent = `队列 ${q.active ?? "—"} / ${q.capacity ?? 32}`;
    } catch (_) {
      $("#svc-dot").className = "dot bad";
      $("#svc-label").textContent = "服务离线";
    }
  }

  async function loadPresets() {
    try {
      const data = await api("/api/v1/presets");
      state.presets = data.presets || [];
      state.defaultPreset = data.default || state.presets[0]?.id;
      renderPresets();
      if (state.defaultPreset) loadPreset(state.defaultPreset);
      else toast("没有可用预设。", "error");
    } catch (error) {
      toast(`预设加载失败：${error.message}`, "error");
      $("#preset-grid").innerHTML = `<div class="empty">无法加载<small>请确认服务已启动</small></div>`;
    }
  }

  function loadPreset(id) {
    const preset = state.presets.find((item) => item.id === id);
    if (!preset) return;
    state.presetId = preset.id;
    state.model = preset.model;
    state.config = clone(preset.config);
    state.train = 0;
    state.name = `${preset.label} · ${nowName()}`;
    state.selected = isVisualModel(preset.model)
      ? {type: "reactor", index: 0}
      : isTopologyModel(preset.model)
        ? {type: "unit", id: preset.config?.units?.[0]?.id || ""}
        : {type: "influent"};
    if (preset.model === "asm2d-adm1-loop") {
      state.config = state.config.plant ? state.config : {plant: state.config};
      state.durationMin = 43200;
      state.sludgeDays = 30;
    } else if (isDaysModel(preset.model)) {
      state.durationMin = preset.model === "adm1" ? 14400 : 28800;
      state.sludgeDtDays = 0.002;
    } else {
      state.durationMin = (preset.model === "asm1" || isParallelModel(preset.model)) ? 1440 : 43200;
    }
    state.dtMin = 1;
    state.sampleEveryMin = (preset.model === "asm1" || isParallelModel(preset.model)) ? 60 : 360;
    state.exp = null;
    state.samples = [];
    state.topologyHistory = [];
    state.topologyFuture = [];
    state.detailSeq += 1;
    if (state.source) { state.source.close(); state.source = null; }
    validate();
    renderPresets();
    renderRun();
    renderScenarios();
    renderFlow();
    renderInspector();
    renderTelemetry();
  }

  function adoptExperimentConfig() {
    const exp = state.exp;
    const spec = exp?.spec;
    if (!spec || !spec.config || !spec.model) { toast("当前实验没有保存可载入的配置。", "warn"); return; }
    const model = spec.model;
    const known = ["asm2d", "asm2d-parallel", "asm2d-adm1-loop", "asm1", "adm1", "sludge-line"];
    if (!known.includes(model)) { toast(`暂不支持载入模型 ${model} 的配置。`, "warn"); return; }
    state.presetId = null;
    state.model = model;
    state.config = clone(spec.config);
    state.train = 0;
    state.selected = isVisualModel(model)
      ? {type: "reactor", index: 0}
      : isTopologyModel(model)
        ? {type: "unit", id: state.config?.units?.[0]?.id || ""}
        : {type: "influent"};
    state.durationMin = Math.max(1, num(spec.duration_min, state.durationMin));
    state.dtMin = num(spec.dt_min, 1);
    state.sampleEveryMin = Math.max(1, num(spec.sample_every_min, state.sampleEveryMin));
    state.sludgeDays = Math.max(1, num(spec.sludge_days, state.sludgeDays));
    state.sludgeDtDays = num(spec.sludge_dt_days, state.sludgeDtDays);
    state.name = `${exp.name || "实验"} · 复跑`;
    state.topologyHistory = [];
    state.topologyFuture = [];
    validate();
    renderPresets();
    renderRun();
    renderScenarios();
    renderFlow();
    renderInspector();
    switchTab("run");
    toast("已载入该实验的模型与工艺配置，可修改后再次启动。");
  }

  function setModel(model) {
    if (model === state.model) return;
    if (isParallelModel(model) || isParallelModel(state.model)) {
      const preset = state.presets.find((item) => item.model === model);
      if (preset) loadPreset(preset.id);
      return;
    }
    if (isVisualModel(model)) {
      const plant = isVisualModel(state.model) && getPlant() ? clone(getPlant()) : null;
      if (!plant) {
        const fallback = state.presets.find((p) => p.model === model);
        if (fallback) loadPreset(fallback.id);
        return;
      }
      state.model = model;
      state.config = model === "asm2d-adm1-loop" ? {plant: plant} : plant;
      state.selected = {type: "reactor", index: 0};
      state.topologyHistory = [];
      state.topologyFuture = [];
      updateTopologyHistoryButtons();
      validate(); renderRun(); renderScenarios(); renderFlow(); renderInspector();
      return;
    }
    const preset = state.presets.find((p) => p.model === model && (model !== "asm1" || Array.isArray(p.config?.units)));
    if (preset) loadPreset(preset.id);
    else { state.model = model; renderRun(); }
  }

  let jsonReturnFocus = null;

  function openJson() {
    if (!state.config) return;
    jsonReturnFocus = document.activeElement;
    $("#json-text").value = JSON.stringify(state.config, null, 2);
    $("#json-modal").classList.remove("hidden");
    setTimeout(() => $("#json-text").focus(), 50);
  }

  function closeJson() {
    const modal = $("#json-modal");
    if (!modal || modal.classList.contains("hidden")) return;
    modal.classList.add("hidden");
    if (jsonReturnFocus && typeof jsonReturnFocus.focus === "function") jsonReturnFocus.focus();
    jsonReturnFocus = null;
  }

  function configShapeIssue(model, config) {
    if (!config || typeof config !== "object" || Array.isArray(config)) return "config 必须是 JSON 对象";
    if (model === "asm2d" && !Array.isArray(config.reactors)) return "ASM2d 整厂配置必须是 plant 对象（含 reactors 数组），不需要 {plant:...} 包装";
    if (model === "asm2d-parallel" && !Array.isArray(config.trains)) return "ASM2d 多系列配置需要 {trains:[...]}";
    if (model === "asm2d-adm1-loop" && (!config.plant || !Array.isArray(config.plant.reactors))) return "ASM2d+ADM1 闭环配置需要 {plant:{reactors:[...]}}";
    if (model === "asm1" && !Array.isArray(config.units)) return "ASM1 拓扑配置需要 {units:[...], connections:[...]}";
    return null;
  }

  function applyJson() {
    try {
      const value = JSON.parse($("#json-text").value);
      const issue = configShapeIssue(state.model, value);
      if (issue) throw new Error(issue);
      state.topologyHistory = [];
      state.topologyFuture = [];
      state.config = value;
      if (isParallelModel(state.model)) state.train = 0;
      state.selected = isVisualModel(state.model)
        ? {type: "reactor", index: 0}
        : isTopologyModel(state.model)
          ? {type: "unit", id: value.units?.[0]?.id || ""}
          : {type: "influent"};
      closeJson();
      validate(); renderFlow(); renderInspector();
      toast("配置已应用；服务端仍会复核。");
    } catch (error) {
      toast(`JSON 无效：${error.message}`, "error");
    }
  }

  function exportJson() {
    if (!state.config) return;
    const blob = new Blob([JSON.stringify({model: state.model, config: state.config}, null, 2)], {type: "application/json"});
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `aquapilot-${state.model}-${Date.now()}.json`;
    document.body.appendChild(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 3000);
  }

  function importJson(file) {
    const reader = new FileReader();
    reader.onload = () => {
      try {
        const parsed = JSON.parse(reader.result);
        if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) throw new Error("配置文件必须是 JSON 对象");
        let model = state.model;
        let config = parsed.config !== undefined ? parsed.config : parsed;
        if (parsed.config !== undefined && parsed.model !== undefined) {
          const known = ["asm2d", "asm2d-parallel", "asm2d-adm1-loop", "asm1", "adm1", "sludge-line"];
          if (!known.includes(parsed.model)) throw new Error(`不支持的模型：${parsed.model}`);
          model = parsed.model;
        }
        const issue = configShapeIssue(model, config);
        if (issue) throw new Error(issue);
        state.presetId = null;
        state.model = model;
        state.config = config;
        state.train = 0;
        state.selected = isVisualModel(model)
          ? {type: "reactor", index: 0}
          : isTopologyModel(model)
            ? {type: "unit", id: config.units?.[0]?.id || ""}
            : {type: "influent"};
        state.topologyHistory = [];
        state.topologyFuture = [];
        validate(); renderPresets(); renderRun(); renderScenarios(); renderFlow(); renderInspector(); updateTopologyHistoryButtons();
        toast("配置已导入。");
      } catch (error) { toast(`导入失败：${error.message}`, "error"); }
    };
    reader.readAsText(file);
  }

  function bindEvents() {
    $$("[data-tab]").forEach((button) => button.addEventListener("click", () => switchTab(button.dataset.tab)));
    $(".tabnav").addEventListener("keydown", (event) => {
      if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) return;
      const buttons = $$("[data-tab]");
      const current = buttons.findIndex((button) => button.dataset.tab === state.tab);
      let next = current;
      if (event.key === "ArrowRight") next = (current + 1) % buttons.length;
      else if (event.key === "ArrowLeft") next = (current - 1 + buttons.length) % buttons.length;
      else if (event.key === "Home") next = 0;
      else if (event.key === "End") next = buttons.length - 1;
      event.preventDefault();
      switchTab(buttons[next].dataset.tab);
      buttons[next].focus();
    });
    $("#goto-topology").addEventListener("click", () => switchTab("topology"));
    $("#preset-grid").addEventListener("click", (event) => {
      const button = event.target.closest("[data-preset]");
      if (button) loadPreset(button.dataset.preset);
    });
    $("#model").addEventListener("change", (event) => setModel(event.target.value));
    $("#exp-name").addEventListener("input", (event) => { state.name = event.target.value; });
    $("#duration").addEventListener("input", (event) => {
      const value = num(event.target.value, 0);
      state.durationMin = isDaysModel(state.model) ? Math.max(1, value * 1440) : Math.max(1, value);
      $("#duration-hint").textContent = durationHint();
    });
    $("#dt").addEventListener("input", (event) => {
      const value = num(event.target.value, 0);
      if (isDaysModel(state.model)) state.sludgeDtDays = value;
      else state.dtMin = value;
    });
    $("#sample-every").addEventListener("input", (event) => { state.sampleEveryMin = Math.max(1, num(event.target.value, 60)); });
    $("#sludge-days").addEventListener("input", (event) => { state.sludgeDays = Math.max(1, num(event.target.value, 30)); });
    $("#launch").addEventListener("click", launch);
    $("#add-reactor-top").addEventListener("click", addReactor);
    $("#select-pac").addEventListener("click", () => {
      if (!getPlant()?.pac) { toast("当前配置没有 PAC；用高级 JSON 添加 pac 节点。", "warn"); return; }
      state.selected = {type: "pac"}; renderFlow(); renderInspector();
    });
    $("#select-tertiary").addEventListener("click", () => {
      if (!getPlant()?.tertiary) { toast("当前配置没有三级过滤；用高级 JSON 添加 tertiary 节点。", "warn"); return; }
      state.selected = {type: "tertiary"}; renderFlow(); renderInspector();
    });
    $("#reset-preset").addEventListener("click", () => loadPreset(state.presetId));
    document.addEventListener("keydown", (event) => {
      if (!(isTopologyModel(state.model) || isVisualModel(state.model)) || !(event.ctrlKey || event.metaKey)) return;
      if (["INPUT", "TEXTAREA", "SELECT"].includes(event.target.tagName)) return;
      const key = event.key.toLowerCase();
      if (key === "z") { event.preventDefault(); event.shiftKey ? redoTopology() : undoTopology(); }
      else if (key === "y") { event.preventDefault(); redoTopology(); }
    });
    $("#topo-save").addEventListener("click", saveCurrentTopology);
    $("#topo-name").addEventListener("keydown", (event) => { if (event.key === "Enter") { event.preventDefault(); saveCurrentTopology(); } });
    $("#topo-library").addEventListener("click", (event) => {
      const load = event.target.closest("[data-topo-load]");
      const del = event.target.closest("[data-topo-del]");
      if (load) loadSavedTopology(load.dataset.topoLoad);
      else if (del) deleteSavedTopology(del.dataset.topoDel);
    });
    $("#open-json").addEventListener("click", openJson);
    $("#json-close").addEventListener("click", closeJson);
    $("#json-modal").addEventListener("click", (event) => { if (event.target === $("#json-modal")) closeJson(); });
    document.addEventListener("keydown", (event) => {
      const modal = $("#json-modal");
      if (!modal || modal.classList.contains("hidden")) return;
      if (event.key === "Escape") { closeJson(); return; }
      if (event.key !== "Tab") return;
      // Keep keyboard focus inside the JSON dialog while it is open.
      const focusables = $$("#json-modal button, #json-modal textarea, #json-modal input, #json-modal select, #json-modal a[href]")
        .filter((el) => !el.disabled && el.getClientRects().length);
      if (!focusables.length) return;
      const first = focusables[0];
      const last = focusables[focusables.length - 1];
      if (!modal.contains(document.activeElement)) { event.preventDefault(); first.focus(); }
      else if (event.shiftKey && document.activeElement === first) { event.preventDefault(); last.focus(); }
      else if (!event.shiftKey && document.activeElement === last) { event.preventDefault(); first.focus(); }
    });
    $("#json-apply").addEventListener("click", applyJson);
    $("#json-format").addEventListener("click", () => {
      try { $("#json-text").value = JSON.stringify(JSON.parse($("#json-text").value), null, 2); }
      catch (error) { toast(`JSON 无效：${error.message}`, "error"); }
    });
    $("#export-json").addEventListener("click", exportJson);
    $("#import-btn").addEventListener("click", () => $("#import-file").click());
    $("#import-file").addEventListener("change", (event) => {
      const file = event.target.files[0];
      if (file) importJson(file);
      // Reset so selecting the same file again still fires change.
      event.target.value = "";
    });
    $("#cancel-exp").addEventListener("click", async () => {
      if (!state.activeId) return;
      try {
        const response = await fetch(`/api/v1/experiments/${encodeURIComponent(state.activeId)}/cancel`, {method: "POST", headers: authHeaders()});
        const payload = await response.json();
        if (!response.ok) {
          if (response.status === 401) noteUnauthorized();
          throw new Error(payload.detail || payload.code || response.statusText);
        }
        state.exp = {...(state.exp || {}), ...payload};
        renderTelemetry();
        toast(`已请求取消（${statusLabel(payload.status)}）`);
        if (!state.source) watch(state.activeId);
      } catch (error) { toast(`取消失败：${error.message}`, "error"); }
    });
    $("#refresh-exp").addEventListener("click", () => { if (state.activeId) loadDetail(state.activeId, true); });
    $("#adopt-exp-config").addEventListener("click", adoptExperimentConfig);
    $("#chart-metric").addEventListener("change", (event) => { state.chartMetric = event.target.value; renderChart(); });
    document.querySelector(".flow-scroll")?.addEventListener("scroll", updateFlowScrollHint, {passive: true});
    window.addEventListener("resize", updateFlowScrollHint);
    if (typeof ResizeObserver !== "undefined") {
      const flowObserver = new ResizeObserver(updateFlowScrollHint);
      const flowScroller = document.querySelector(".flow-scroll");
      if (flowScroller) flowObserver.observe(flowScroller);
      const flowInner = $("#flow");
      if (flowInner) flowObserver.observe(flowInner);
    }
    // Link ARIA tabs with their panels and support Left/Right/Home/End keyboard navigation.
    $$(".tabnav [data-tab]").forEach((button) => {
      const name = button.dataset.tab;
      const panel = document.querySelector(`[data-tab-panel="${name}"]`);
      button.id = `tab-${name}`;
      if (panel) {
        panel.id = `panel-${name}`;
        button.setAttribute("aria-controls", panel.id);
        panel.setAttribute("aria-labelledby", button.id);
      }
    });
    $(".tabnav")?.addEventListener("keydown", (event) => {
      const current = event.target.closest("[data-tab]");
      if (!current) return;
      const tabs = $$(".tabnav [data-tab]");
      const index = tabs.indexOf(current);
      let next = null;
      if (event.key === "ArrowRight") next = tabs[(index + 1) % tabs.length];
      else if (event.key === "ArrowLeft") next = tabs[(index - 1 + tabs.length) % tabs.length];
      else if (event.key === "Home") next = tabs[0];
      else if (event.key === "End") next = tabs[tabs.length - 1];
      else return;
      event.preventDefault();
      switchTab(next.dataset.tab, {keepHash: false, keepScroll: false});
      next.focus();
    });
    $("#set-token").addEventListener("click", () => { if (state.accountsEnabled) openAccountDialog(); else openTokenDialog(); });
    $("#account-btn")?.addEventListener("click", () => openAccountDialog());
    $("#auth-banner-btn").addEventListener("click", () => { if (state.accountsEnabled) openAccountDialog(); else openTokenDialog(); });
    $("#auth-token-save").addEventListener("click", () => applyTokenFromDialog(false));
    $("#auth-token-clear").addEventListener("click", () => applyTokenFromDialog(true));
    $("#auth-token-cancel").addEventListener("click", () => { $("#auth-dialog")?.close(); });
    $("#auth-token-input").addEventListener("keydown", (event) => { if (event.key === "Enter") { event.preventDefault(); applyTokenFromDialog(false); } });
    $("#account-close")?.addEventListener("click", closeAccountDialog);
    $("#account-done")?.addEventListener("click", closeAccountDialog);
    $("#account-tab-login")?.addEventListener("click", () => setAccountTab("login"));
    $("#account-tab-register")?.addEventListener("click", () => setAccountTab("register"));
    $("#account-login-form")?.addEventListener("submit", (event) => { event.preventDefault(); submitAccountAuth("login"); });
    $("#account-register-form")?.addEventListener("submit", (event) => { event.preventDefault(); submitAccountAuth("register"); });
    $("#account-logout")?.addEventListener("click", logoutAccount);
    $("#account-token-link")?.addEventListener("click", () => { closeAccountDialog(); openTokenDialog(); });
    ["#login-identifier", "#login-password", "#register-username", "#register-email", "#register-password"].forEach((selector) => {
      $(selector)?.addEventListener("input", clearAccountError);
    });
    window.addEventListener("focus", () => refreshRole({announce: true}));
    document.addEventListener("visibilitychange", () => { if (!document.hidden) refreshRole({announce: true}); });
    window.addEventListener("hashchange", () => {
      const name = location.hash.replace("#", "") || "run";
      if (TAB_NAMES.includes(name) && name !== state.tab) switchTab(name, {keepHash: true});
    });
    $("#study-add-variant").addEventListener("click", () => { addVariantRow(); saveStudyDraft(); });
    $("#study-variants").addEventListener("click", (event) => {
      const del = event.target.closest("[data-variant-del]");
      if (!del) return;
      if ($$("#study-variants .variant-row").length <= 1) { toast("至少保留一个变体。", "warn"); return; }
      del.closest(".variant-row").remove();
      saveStudyDraft();
    });
    $("#study-add-objective").addEventListener("click", () => { addObjectiveRow(); saveStudyDraft(); });
    $("#study-base-preset").addEventListener("change", () => { syncStudyDurationFromBase(true); saveStudyDraft(); });
    $("#study-duration-days").addEventListener("input", () => { updateStudyBaseHint(); saveStudyDraft(); });
    $("#study-duration-days").addEventListener("change", () => { updateStudyBaseHint(); saveStudyDraft(); });
    $("#study-detail").addEventListener("click", (event) => {
      const cancel = event.target.closest("[data-study-cancel]");
      if (cancel) armStudyCancel(cancel.dataset.studyCancel, cancel);
    });
    $("#study-objectives").addEventListener("click", (event) => {
      const del = event.target.closest("[data-objective-del]");
      if (!del) return;
      del.closest(".objective-row")?.remove();
      syncObjectiveEmpty();
      saveStudyDraft();
    });
    $("#study-objectives").addEventListener("change", (event) => {
      const metric = event.target.closest("[data-objective-metric]");
      if (metric) {
        const def = objectiveDef(metric.value);
        const dir = metric.closest(".objective-row")?.querySelector("[data-objective-direction]");
        if (def && dir) dir.value = def.recommended;
      }
      saveStudyDraft();
    });
    $("#study-create").addEventListener("input", saveStudyDraft);
    $("#study-create").addEventListener("change", saveStudyDraft);
    $("#study-create-btn").addEventListener("click", createStudy);
    $("#open-api").addEventListener("click", () => window.open("/api/openapi.json", "_blank", "noopener"));
    $("#inspector").addEventListener("input", (event) => {
      const target = event.target.closest("[data-bind]");
      if (!target) return;
      const bind = target.dataset.bind;
      const value = target.type === "number" ? num(target.value, 0) : target.value;
      setPath(bind, value);
      if (bind === "reactor.name" || bind === "unit.name" || isTopologyModel(state.model)) refreshFlowAfterEdit(bind);
      if (bind.startsWith("pac.") || bind.startsWith("tertiary.")) renderStageChips();
      validate();
    });
    $("#inspector").addEventListener("change", (event) => {
      const target = event.target.closest("[data-bind]");
      if (!target) return;
      const bind = target.dataset.bind;
      const value = target.type === "number" ? num(target.value, 0) : target.value;
      if (isTopologyModel(state.model) && ["unit.type", "edge.recycle"].includes(bind)) pushTopologyHistory();
      setPath(bind, value);
      validate();
      const structuralFlow = bind === "unit.type" || bind === "edge.recycle" || bind === "reactor.kind" || bind === "clarifier.layers" || bind.startsWith("recycle.");
      if (structuralFlow) renderFlow();
      else refreshFlowAfterEdit(bind);
      // Only rebuild the inspector when the edited field changes its shape.
      // Rebuilding on every blur (e.g. after renaming a pond) used to destroy
      // the next input mid-click, forcing users to click twice.
      const rebuildInspector = bind === "unit.type" || bind === "reactor.kind";
      if (rebuildInspector) {
        renderInspector();
      } else if (bind === "unit.name" || bind === "reactor.name") {
        const heading = $("#inspector .inspector-head h2");
        if (heading) heading.textContent = String(target.value || "");
      }
      if (bind.startsWith("pac.") || bind.startsWith("tertiary.")) renderStageChips();
    });
    $("#inspector").addEventListener("click", (event) => {
      const action = event.target.closest("[data-action]")?.dataset.action;
      if (!action) return;
      if (action === "move-up") moveReactor(-1);
      else if (action === "move-down") moveReactor(1);
      else if (action === "duplicate-reactor") {
        const plant = getPlant(); const index = state.selected.index;
        if (!plant || !plant.reactors[index]) return;
        const copy = clone(plant.reactors[index]);
        copy.id = `${copy.id || "reactor"}-copy`;
        copy.name = `${copy.name || copy.id} 副本`;
        plant.reactors.splice(index + 1, 0, copy);
        const shift = (value) => Number(value) > index ? Number(value) + 1 : Number(value);
        (plant.internal_recycles || []).forEach((recycle) => {
          recycle.from = shift(recycle.from);
          recycle.to = shift(recycle.to);
        });
        if (plant.clarifier) plant.clarifier.ras_reactor = shift(plant.clarifier.ras_reactor);
        if (plant.pac) plant.pac.reactor = shift(plant.pac.reactor);
        state.selected = {type: "reactor", index: index + 1};
        validate(); renderFlow(); renderInspector();
      } else if (action === "delete-reactor") deleteReactor();
      else if (action === "delete-topology-unit") deleteTopologyUnit();
      else if (action === "delete-topology-edge") deleteTopologyEdge();
      else if (action === "add-topology-edge") addTopologyEdge();
      else if (action === "delete-recycle") {
        const plant = getPlant(); const index = state.selected.index;
        if (!plant || !plant.internal_recycles?.[index]) return;
        plant.internal_recycles.splice(index, 1);
        state.selected = {type: "influent"};
        validate(); renderFlow(); renderInspector();
      }
    });
  }

  function renderIndustrial() {
    const row = $("#adapter-row");
    const points = state.industrial.points || [];
    const adapters = state.industrial.adapters || [];
    const real = state.industrial.real === true;
    const allConnected = state.industrial.allConnected === true;
    $("#gw-mode").textContent = real ? "OPC UA / Modbus / MQTT · REAL" : "OPC UA / Modbus / MQTT · MOCK";
    $("#gw-state").textContent = real ? (allConnected ? "real" : "real/error") : "mock";
    const opcuaRuntime = state.industrial.opcuaRuntime || {};
    const security = opcuaRuntime.security_policy
      ? `${opcuaRuntime.security_policy} · ${opcuaRuntime.security_mode} · ${opcuaRuntime.auth}${opcuaRuntime.secure_write_ready ? " · 安全写就绪" : ""}${opcuaRuntime.transport === "subscription" ? ` · 订阅 ${opcuaRuntime.subscription_items || 0} 点` : ""}`
      : "未配置";
    const mqttRuntime = state.industrial.mqttRuntime;
    const mqttTls = mqttRuntime?.tls ? `TLS${mqttRuntime.mtls ? " · mTLS" : ` ${mqttRuntime.tls_server_name || ""}`}${mqttRuntime.tls_server_cert_pinned ? " · pin" : ""}` : "明文";
    const mqttSecurity = mqttRuntime && mqttRuntime.state !== "disabled" && mqttRuntime.tls !== undefined
      ? `${mqttTls} · ${mqttRuntime.auth || "unknown"} · QoS ${mqttRuntime.qos ?? 0}`
      : "未配置";
    $("#gw-security").innerHTML = `OPC UA 安全通道：${esc(security)}<br>MQTT：${esc(mqttSecurity)}`;
    row.innerHTML = adapters.map((adapter) => {
      const count = adapter.points ?? points.filter((point) => point.adapter === adapter.kind).length;
      const runtime = adapter.runtime || {};
      const runtimeCount = runtime.messages ?? (runtime.transport === "subscription" ? runtime.notifications : runtime.polls);
      const runtimeUnit = adapter.kind === "mqtt" ? "msg" : (runtime.transport === "subscription" ? "notif" : "poll");
      const stateText = adapter.connected === false ? " · 断开" : (runtimeCount ? ` · ${runtimeCount} ${runtimeUnit}` : "");
      return `<span class="adapter-chip" title="${esc(adapter.endpoint || adapter.error || "")}"><i></i>${esc(adapter.kind)} · ${count}${stateText}</span>`;
    }).join("") || `<span class="adapter-chip">未连接</span>`;
    const mqttLive = state.industrial.mqttRuntime?.state !== "disabled" && state.industrial.mqttRuntime?.state !== undefined;
    const opcuaLive = state.industrial.opcuaRuntime?.state !== "disabled" && state.industrial.opcuaRuntime?.state !== undefined;
    let telemetry = [];
    if (mqttLive) {
      telemetry = points.filter((point) => point.adapter === "mqtt" && point.kind === "measurement")
        .map((point) => ({label: point.label, unit: point.unit, value: point.value, quality: point.quality}));
    } else if (opcuaLive) {
      telemetry = (state.industrial.opcuaRuntime?.last_values || []).map((item) => {
        const point = points.find((candidate) => candidate.id === item.point_id) || {};
        return {label: point.label || item.point_id, unit: point.unit || "", value: item.value, quality: point.quality || "good"};
      });
    }
    $("#gw-telemetry").innerHTML = telemetry.map((item) => `<div class="gw-metric"><span>${esc(item.label)}</span><b class="${item.quality === "good" ? "" : "bad"}">${fmt(item.value, 3)} <small>${esc(item.unit)}</small></b></div>`).join("") || `<div class="gw-metric"><span>遥测</span><b>等待消息</b></div>`;
    const select = $("#gw-point");
    const writable = (state.industrial.points || []).filter((point) => point.writable);
    const previousPoint = state.industrial.selectedPoint;
    const keep = writable.some((point) => point.id === previousPoint) ? previousPoint : writable[0]?.id;
    select.innerHTML = writable.map((point) => `<option value="${esc(point.id)}">${esc(point.label)} · ${esc(point.unit)}</option>`).join("");
    if (keep) select.value = keep;
    const selected = writable.find((point) => point.id === select.value) || writable[0];
    if (selected) {
      if (selected.id !== previousPoint) $("#gw-value").value = selected.value;
      $("#gw-value").placeholder = `${selected.min}–${selected.max}`;
    }
    state.industrial.selectedPoint = selected?.id || null;
    const last = state.industrial.last;
    const auditAction = last && last.action && last.action !== "industrial.write" ? `${last.action} · ` : "";
    $("#audit-line").textContent = state.industrial.auditError
      ? `审计不可见：${state.industrial.auditError}`
      : last
        ? `#${last.seq} ${auditAction}${last.target} ${fmt(last.previous_value, 3)} → ${fmt(last.new_value, 3)} · ${String(last.hash || "").slice(0, 16)}…`
        : "尚未写入；审计链存在 SQLite。";
  }

  async function loadIndustrial(options = {}) {
    if (state.tab !== "industrial" && !options.force) return;
    try {
      // 只有 admin 能读审计链：先按 /api/auth-required 告诉我们的角色决定要不要发这个请求，
      // 避免 viewer/operator 每次刷新都撞一次 403；403 兜底仍然保留以防角色信息过期。
      const auditAllowed = hasRole("admin");
      const auditMessage = "当前令牌不是 admin 角色，审计链仅 admin 可见";
      const auditCall = auditAllowed && !state.industrial.auditForbidden
        ? api("/api/v1/industrial/audit?limit=1").catch((error) => {
            if (error.problem && error.problem.status === 403) state.industrial.auditForbidden = true;
            return { __error: error.message };
          })
        : Promise.resolve({ __error: auditMessage });
      const [points, adapters, audit, fieldState, pendingConfirmations, assetPayload, orderPayload, sparePayload] = await Promise.all([
        api("/api/v1/industrial/points"),
        api("/api/v1/industrial/adapters"),
        auditCall,
        api("/api/v1/automation/field-state"),
        api("/api/v1/automation/field-confirmations?status=pending&limit=5"),
        api("/api/v1/assets"),
        api("/api/v1/maintenance/orders?limit=8"),
        api("/api/v1/spare-parts"),
      ]);
      state.industrial.points = points.points || [];
      state.industrial.adapters = adapters.adapters || [];
      state.industrial.auditError = !auditAllowed || state.industrial.auditForbidden
        ? auditMessage
        : audit.__error || "";
      state.industrial.last = audit.records?.[0] || state.industrial.last;
      state.industrial.real = adapters.real === true;
      state.industrial.allConnected = adapters.all_connected === true;
      state.industrial.mqttRuntime = adapters.mqtt_runtime || null;
      state.industrial.opcuaRuntime = adapters.opcua_runtime || null;
      state.fieldState = fieldState;
      state.fieldPending = pendingConfirmations.items || [];
      state.assets = assetPayload;
      state.assetOrders = orderPayload.items || [];
      state.spareParts = sparePayload;
      const gwMeta = $("#ind-sub-meta-gateway");
      if (gwMeta) gwMeta.textContent = adapters.real === true ? "真实适配器" : (adapters.all_connected === true ? "模拟·已连接" : "模拟网关");
      renderIndustrial();
      renderFieldState();
      renderFieldPending();
      renderAssets();
    } catch (error) {
      const needToken = error.problem && error.problem.status === 401;
      const offline = !error.problem;
      $("#adapter-row").innerHTML = needToken
        ? `<span class="adapter-chip">需要 Bearer Token</span>`
        : offline
          ? `<span class="adapter-chip">服务暂时连不上</span>`
          : `<span class="adapter-chip" style="color:var(--red)">网关不可用</span>`;
      $("#audit-line").textContent = needToken
        ? "先填写 Token，再查看网关状态与审计链。"
        : offline
          ? "服务暂时连不上，恢复后会自动刷新。"
          : error.message;
    }
  }

  function renderFieldState() {
    const s = state.fieldState;
    if (!s) return;
    const tag = $("#field-safety-tag");
    if (tag) tag.textContent = s.emergency_stop ? "急停中 · 禁止自动写" : (s.gateway?.simulated ? "模拟网关 · 未接现场" : "真实网关配置");
    const safetyMeta = $("#ind-sub-meta-safety");
    if (safetyMeta) safetyMeta.textContent = s.emergency_stop ? "急停" : (s.policy === "auto_with_guardrails" ? "自动写" : s.policy === "simulation" ? "仿真内" : (s.policy || "仿真"));
    const select = $("#field-policy");
    if (select && document.activeElement !== select) select.value = s.policy || "simulation";
    const gw = $("#field-gateway-note");
    if (gw) gw.textContent = s.gateway?.note || "—";
    const labels = Object.fromEntries((s.allowed_policies || []).map((item) => [item.value, item.label]));
    const note = $("#field-state-note");
    if (note) {
      const time = s.updated_at ? new Date(s.updated_at * 1000).toLocaleString() : "—";
      const dm = s.deadman || {};
      const dmText = dm.armed ? `独立心跳监控中（${dm.age_seconds ?? 0}s / ${dm.timeout_seconds ?? "—"}s）` : "独立心跳看门狗待命";
      note.textContent = `当前：${labels[s.policy] || s.policy || "simulation"}${s.emergency_stop ? " · 急停中" : ""} · ${dmText} · 更新 ${time}${s.reason ? ` · ${String(s.reason).slice(0, 120)}` : ""}`;
    }
    const follow = $("#ai-field-policy")?.querySelector('option[value=""]');
    if (follow) follow.textContent = `跟随现场策略（当前：${labels[s.policy] || s.policy || "simulation"}）`;
    const estop = $("#field-estop");
    if (estop) estop.disabled = state.fieldBusy === true || !hasRole("operator") || s.emergency_stop === true;
    const clear = $("#field-clear-estop");
    if (clear) clear.disabled = state.fieldBusy === true || !hasRole("operator") || s.emergency_stop !== true;
  }

  function renderFieldPending() {
    const box = $("#field-pending");
    if (!box) return;
    const list = Array.isArray(state.fieldPending) ? state.fieldPending : [];
    if (!list.length) {
      box.classList.add("hidden");
      box.innerHTML = "";
      return;
    }
    const can = hasRole("operator") && state.fieldBusy !== true;
    const rows = list.map((item) => {
      const cmds = (item.commands || []).map((c) => `${esc(c.point_id || "?")} ${fmt(c.previous_point_value, 2)} → ${fmt(c.target_point_value, 2)}`).join("；");
      return `<div class="ai-cycle-summary" style="margin-top:8px"><div class="row"><strong>待确认 · 周期 ${esc(item.cycle_no ?? "—")}</strong><span class="ai-badge">${esc(item.status || "pending")}</span></div><div class="hint" style="margin:4px 0 6px">${cmds || "—"}<br>${esc(item.id || "")}</div><div class="btn-row" style="margin-top:0;gap:8px;flex-wrap:wrap"><button class="btn primary" type="button" data-field-confirm="${esc(item.id || "")}" ${can ? "" : "disabled"}>确认写入</button><button class="btn ghost" type="button" data-field-reject="${esc(item.id || "")}" ${can ? "" : "disabled"}>拒绝</button></div></div>`;
    }).join("");
    box.innerHTML = `<div class="card-step"><h3>待确认写入清单</h3><span class="card-note">${list.length} 条 · operator 确认后按最新点位/联锁/限速复核写入</span></div>${rows}`;
    box.classList.remove("hidden");
  }

  async function decideFieldPending(id, confirm) {
    if (!id || state.fieldBusy) return;
    state.fieldBusy = true;
    applyRoleGates();
    renderFieldPending();
    try {
      const action = confirm ? "confirm" : "reject";
      const result = await api(`/api/v1/automation/field-confirmations/${encodeURIComponent(id)}/${action}`, {
        method: "POST",
        body: JSON.stringify({note: confirm ? "UI 确认写入" : "UI 拒绝"}),
      });
      toast(confirm ? `已确认写入 ${result.applied_count ?? 0} 点（审计 #${result.audit_seq}）` : `已拒绝待确认清单（审计 #${result.audit_seq}）`);
      await loadIndustrial({force: true});
    } catch (error) {
      toast(`${confirm ? "确认写入" : "拒绝"}失败：${error.message}`, "error");
      await loadIndustrial({force: true}).catch(() => {});
    } finally {
      state.fieldBusy = false;
      applyRoleGates();
      renderFieldState();
      renderFieldPending();
    }
  }

  const ASSET_ACTION_LABELS = {
    report_fault: "上报故障",
    reset_fault: "故障复位",
    start_maintenance: "开始检修",
    complete_maintenance: "完成检修",
    trip_esd: "ESD 跳闸",
    reset_esd: "复位 ESD",
    set_standby: "转备机",
    start_running: "启动运行",
  };

  function renderAssets() {
    const list = $("#asset-list");
    if (!list) return;
    const data = state.assets;
    const summary = $("#asset-summary");
    const stats = $("#asset-stats");
    if (!data) {
      list.innerHTML = `<span class="hint">资产台账暂不可用</span>`;
      if (summary) summary.textContent = "—";
      if (stats) stats.innerHTML = "";
      return;
    }
    const items = Array.isArray(data.items) ? data.items : [];
    const s = data.summary || {};
    const assetsMeta = $("#ind-sub-meta-assets");
    if (assetsMeta) assetsMeta.textContent = `${s.total ?? items.length} 台`;
    const overdue = Number(s.overdue_orders) || 0;
    if (summary) summary.textContent = `${s.total ?? items.length} 台 · 运行 ${s.running ?? 0} · 备机 ${s.standby_backups ?? 0} · 锁定 ${s.blocked ?? 0} · 保养到期 ${s.maintenance_due ?? 0} · 工单 ${s.open_orders ?? 0}${overdue > 0 ? ` · 逾期 ${overdue}` : ""}`;
    if (stats) {
      const avail = finiteNumber(s.availability_avg_pct) ? Number(s.availability_avg_pct) : 100;
      const low = Number(s.spare_low_stock) || 0;
      const active = Number(s.failover_active) || 0;
      const due = Number(s.maintenance_due) || 0;
      stats.innerHTML = [
        `<span class="asset-stat ${avail >= 99 ? "good" : avail >= 95 ? "" : "alert"}">平均可用率 ${fmt(avail, 1)}%</span>`,
        `<span class="asset-stat ${active > 0 ? "alert" : ""}">备机 ${Number(s.standby_backups) || 0} 台${active > 0 ? ` · 自动切换 ${active}` : ""}</span>`,
        `<span class="asset-stat ${low > 0 ? "danger" : "good"}">备件低库存 ${low}</span>`,
        `<span class="asset-stat ${due > 0 ? "alert" : ""}">保养到期 ${due}</span>`,
        overdue > 0 ? `<span class="asset-stat danger">逾期工单 ${overdue}</span>` : "",
      ].join("");
    }
    const can = hasRole("operator") && state.assetBusy !== true && state.assetEsdBusy !== true;
    if (state.assetArm && state.assetArm.until < Date.now()) state.assetArm = null;
    if (state.assetEsdArm && state.assetEsdArm.until < Date.now()) state.assetEsdArm = null;

    // Plant-wide ESD controls (4 s two-click arm).
    const esdBar = $("#asset-esd-bar");
    const esdNote = $("#asset-esd-note");
    const esdTrip = $("#asset-esd-trip");
    const esdReset = $("#asset-esd-reset");
    const esdCount = Number(s.esd_tripped) || 0;
    if (esdBar) esdBar.classList.toggle("active", esdCount > 0);
    if (esdNote) esdNote.textContent = esdCount > 0
      ? `ESD 锁存 ${esdCount}/${items.length} 台 · 复归后恢复触发前状态`
      : `全厂安全位待命 · ${items.length} 台设备`;
    const esdTripArmed = state.assetEsdArm && state.assetEsdArm.key === "trip";
    const esdResetArmed = state.assetEsdArm && state.assetEsdArm.key === "reset";
    if (esdTrip) {
      esdTrip.textContent = esdTripArmed ? "再点确认" : "全厂 ESD 停机";
      esdTrip.className = `btn ${esdTripArmed ? "amber" : "amber"}`;
      esdTrip.disabled = !can || items.length === 0 || esdCount >= items.length;
      esdTrip.title = esdTrip.disabled ? "需要 operator 且当前仍有非 ESD 设备" : "将全部设备置入 ESD 锁存并阻断现场写";
    }
    if (esdReset) {
      esdReset.textContent = esdResetArmed ? "再点确认" : "全厂 ESD 复归";
      esdReset.disabled = !can || esdCount === 0;
      esdReset.title = esdReset.disabled ? "没有处于 ESD 锁存的设备" : "恢复每台设备触发 ESD 前的状态";
    }

    const statusLabels = { running: "运行", standby: "待机", fault: "故障锁存", maintenance: "检修", esd_tripped: "ESD 锁存" };
    const healthLabels = { good: "良好", watch: "关注", poor: "较差", critical: "耗尽" };
    const dueReasonLabels = { runtime: "运行小时", calendar: "日历", both: "运行+日历" };
    const orderTime = (ts) => ts ? new Date(ts * 1000).toLocaleString("zh-CN", { month: "2-digit", day: "2-digit", hour: "2-digit", minute: "2-digit" }) : "—";
    list.innerHTML = items.length ? items.map((asset) => {
      const actions = (asset.actions_allowed || []).map((action) => {
        const key = `${asset.id}:${action}`;
        const armed = state.assetArm && state.assetArm.key === key;
        const label = armed ? "再点确认" : (ASSET_ACTION_LABELS[action] || action);
        return `<button class="btn ${armed ? "amber" : "ghost"}" type="button" data-asset-action="${esc(action)}" data-asset-id="${esc(asset.id)}" ${can ? "" : "disabled"} title="${can ? "" : "设备操作需要 operator；只读或处理中不可用"}">${esc(label)}</button>`;
      }).join("");
      const dueReason = dueReasonLabels[asset.maintenance_due_reason] || "";
      const badges = `<span class="asset-badge ${esc(asset.status || "")}">${esc(asset.status_label || asset.status || "—")}</span>${asset.maintenance_due ? `<span class="asset-badge due">保养到期${dueReason ? ` · ${dueReason}` : ""}</span>` : ""}${asset.fault_code ? `<span class="asset-badge fault">${esc(asset.fault_label || asset.fault_code)}</span>` : ""}${asset.failover_active && asset.status === "running" ? '<span class="asset-badge failover">自动切换中</span>' : ""}${asset.backup_for ? `<span class="asset-badge backup">备机 → ${esc(asset.backup_name || asset.backup_for)}</span>` : ""}`;
      const health = finiteNumber(asset.health_pct) ? Number(asset.health_pct) : 100;
      const healthLabel = healthLabels[asset.health_state] || "";
      const restoreHint = asset.status === "esd_tripped" && asset.pre_esd_status ? ` · 复位后恢复：${statusLabels[asset.pre_esd_status] || asset.pre_esd_status}` : "";
      const meta = `${esc(asset.kind_label || asset.kind || "设备")} · 点位 ${esc(asset.point_id || "—")} · 健康 ${fmt(health, 1)}%${healthLabel ? `（${healthLabel}）` : ""} · 设计寿命 ${fmt(asset.design_life_hours, 0)}h${restoreHint}`;
      const runtimeText = Number(asset.maintenance_due_hours) > 0
        ? `运行 ${fmt(asset.hours_since_service, 1)}h / 周期 ${fmt(asset.maintenance_due_hours, 0)}h（剩 ${fmt(asset.runtime_remaining_hours, 1)}h）`
        : "运行保养关闭";
      const calendarText = asset.calendar_due_at
        ? (asset.calendar_due ? "日历已到期" : `日历 ${fmt(asset.calendar_due_in_days, 1)} 天后到期（每 ${fmt(asset.calendar_due_days, 0)} 天）`)
        : "日历保养关闭";
      const meta2 = `保养：${runtimeText} · ${calendarText}${dueReason ? ` · 到期原因：${dueReason}` : ""} · 工单 ${asset.open_order_count ?? 0}`;
      const r = asset.reliability || {};
      const rel = `可用率 ${fmt(r.availability_pct, 1)}% · 故障 ${Number(r.fault_count) || 0} 次 · MTTR ${r.mttr_hours === null || r.mttr_hours === undefined ? "—" : `${fmt(r.mttr_hours, 2)}h`} · MTBF ${r.mtbf_hours === null || r.mtbf_hours === undefined ? "—" : `${fmt(r.mtbf_hours, 2)}h`}`;
      return `<div class="asset-item"><div class="row"><strong>${esc(asset.name || asset.id)}</strong>${badges}</div><div class="asset-meta">${meta}</div><div class="asset-meta">${meta2}</div><div class="asset-meta">${rel}</div><div class="asset-actions">${actions || '<span class="hint">当前状态无可用操作</span>'}</div></div>`;
    }).join("") : `<span class="hint">暂无资产</span>`;

    // Order creation form asset selector + role gates.
    const assetSelect = $("#asset-order-asset");
    if (assetSelect) {
      const current = assetSelect.value;
      const options = items.map((a) => `<option value="${esc(a.id)}">${esc(a.name || a.id)}</option>`).join("");
      if (assetSelect.dataset.apOptions !== options) {
        assetSelect.innerHTML = options;
        assetSelect.dataset.apOptions = options;
        if (current && items.some((a) => a.id === current)) assetSelect.value = current;
      }
    }
    const orderForm = $("#asset-order-form");
    if (orderForm) {
      const canCreate = can && state.orderBusy !== true;
      Array.from(orderForm.querySelectorAll("input, select, button")).forEach((el) => {
        el.disabled = !canCreate;
        el.title = canCreate ? "" : "新建工单需要 operator；只读或处理中不可用";
      });
    }

    // Spare parts inventory
    const spareWarn = Number(s.spare_low_stock) || 0;
    const spare = state.spareParts;
    const spareCount = $("#spare-part-count");
    const lowCount = $("#spare-low-count");
    const parts = Array.isArray(spare?.items) ? spare.items : [];
    if (spareCount) spareCount.textContent = String(parts.length);
    if (lowCount) { lowCount.textContent = String(spareWarn); lowCount.style.color = spareWarn > 0 ? "var(--amber)" : ""; }
    const spareBox = $("#spare-parts");
    if (spareBox) {
      const canSpare = hasRole("operator") && state.spareBusy !== true;
      if (state.spareArm && state.spareArm.until < Date.now()) state.spareArm = null;
      spareBox.innerHTML = parts.length ? parts.map((part) => {
        const id = part.id || "";
        const makeBtn = (delta, label, tone) => {
          const key = `${id}:${delta}`;
          const armed = state.spareArm && state.spareArm.key === key;
          const text = armed ? "再点确认" : label;
          return `<button class="btn ${armed ? "amber" : tone || "ghost"}" type="button" data-spare-adjust="${delta}" data-spare-id="${esc(id)}" ${canSpare ? "" : "disabled"} title="${canSpare ? "" : "库存调整需要 operator；只读或处理中不可用"}">${text}</button>`;
        };
        const badge = part.low_stock ? `<span class="asset-badge due">低库存${finiteNumber(part.shortage) && Number(part.shortage) > 0 ? ` · 缺 ${fmt(part.shortage, 0)}` : ""}</span>` : "";
        const owner = part.asset_id ? ` · 专用 ${esc(part.asset_name || part.asset_id)}` : "";
        const loc = part.location ? ` · 库位 ${esc(part.location)}` : "";
        return `<div class="spare-item ${part.low_stock ? "low" : ""}"><div class="spare-main"><strong>${esc(part.name || id)}</strong>${badge}<span class="spare-qty">${fmt(part.on_hand, 1)} / 最低 ${fmt(part.min_quantity, 1)} ${esc(part.unit || "件")}</span><span class="hint">${esc(part.sku || "—")}${loc}${owner}</span></div><div class="spare-actions">${makeBtn(1, "入库 +1", "ghost")}${makeBtn(-1, "领用 -1", "ghost")}</div></div>`;
      }).join("") : `<div class="asset-empty">暂未登记备件；可通过 POST /api/v1/spare-parts 登记。</div>`;
    }

    const orders = Array.isArray(state.assetOrders) ? state.assetOrders : [];
    const count = $("#asset-order-count");
    if (count) count.textContent = String(orders.length);
    const ordersBox = $("#asset-orders");
    if (ordersBox) {
      const canOrder = hasRole("operator") && state.orderBusy !== true;
      if (state.orderArm && state.orderArm.until < Date.now()) state.orderArm = null;
      ordersBox.innerHTML = orders.length ? orders.map((order) => {
        const terminal = order.status === "completed" || order.status === "cancelled";
        const id = order.id || "";
        const armBtn = (action, label, attr, tone) => {
          const key = `order:${id}:${action}`;
          const armed = state.orderArm && state.orderArm.key === key;
          return `<button class="btn ${armed ? "amber" : tone || "ghost"}" type="button" ${attr}="${esc(id)}" ${canOrder ? "" : "disabled"} title="${canOrder ? "" : "工单操作需要 operator；只读或处理中不可用"}">${armed ? "再点确认" : label}</button>`;
        };
        const orderButtons = [];
        if (!terminal) {
          if (order.status === "open") {
            orderButtons.push(armBtn("start", "开始维修", "data-order-start", "primary"));
            if (order.cancel_allowed) orderButtons.push(armBtn("cancel", "取消工单", "data-order-cancel", "ghost"));
          }
          orderButtons.push(`<button class="btn ${state.orderArm && state.orderArm.key === `order:${id}:complete` ? "amber" : "ghost"}" type="button" data-order-complete="${esc(id)}" ${canOrder ? "" : "disabled"} title="${canOrder ? "" : "完成工单需要 operator；只读或处理中不可用"}">${state.orderArm && state.orderArm.key === `order:${id}:complete` ? "再点确认" : "完成工单"}</button>`);
        }
        const action = orderButtons.length ? `<div class="asset-order-actions">${orderButtons.join("")}</div>` : "";
        const priority = order.priority || "normal";
        const due = order.due_at ? (order.overdue ? `已逾期 · 截止 ${orderTime(order.due_at)}` : `截止 ${orderTime(order.due_at)}`) : "无截止时间";
        const assignee = order.assignee ? `负责人 ${esc(order.assignee)}` : "未指派";
        const meta = `<div class="asset-order-meta"><span class="asset-order-priority ${esc(priority)}">${esc(order.priority_label || priority)}</span><span>${assignee}</span><span>计划 ${fmt(order.planned_hours, 1)}h</span><span>${due}</span>${order.status === "in_progress" ? "<span>已开始</span>" : ""}</div>`;
        return `<div class="asset-order ${esc(order.status || "")}${order.overdue ? " overdue" : ""}"><div class="asset-order-head"><div><b>${esc(order.title || "维护工单")}</b> · ${esc(order.asset_name || order.asset_id || "—")} · ${esc(order.status_label || order.status || "—")}</div>${action}</div>${meta}${esc(order.trigger_label || order.trigger || "—")} · ${esc(order.notes || "—")} <span class="exp-id">${esc(id)}</span></div>`;
      }).join("") : `<span class="hint">暂无维护工单</span>`;
    }
  }

  async function assetAction(id, action) {
    if (!id || !action || state.assetBusy) return;
    const key = `${id}:${action}`;
    const now = Date.now();
    if (!state.assetArm || state.assetArm.key !== key || state.assetArm.until < now) {
      state.assetArm = {key, until: now + 4000};
      renderAssets();
      setTimeout(() => {
        if (state.assetArm && state.assetArm.key === key) {
          state.assetArm = null;
          renderAssets();
        }
      }, 4100);
      return;
    }
    state.assetArm = null;
    state.assetBusy = true;
    applyRoleGates();
    try {
      const body = {action, reason: `UI 设备操作：${ASSET_ACTION_LABELS[action] || action}`};
      if (action === "report_fault") body.fault_code = "OPERATOR_REPORTED";
      if (action === "start_maintenance") body.title = "UI 现场检修";
      const result = await api(`/api/v1/assets/${encodeURIComponent(id)}/transition`, {
        method: "POST",
        body: JSON.stringify(body),
      });
      const activated = result.failover?.activated || [];
      const released = result.failover?.released || [];
      let tail = "";
      if (activated.length) tail += `；备机 ${activated.map((a) => a.name || a.id).join("、")} 已自动接管`;
      if (released.length) tail += `；备机 ${released.map((a) => a.name || a.id).join("、")} 已释放回待命`;
      toast(`设备已更新：${result.asset?.name || id} → ${result.asset?.status_label || result.asset?.status || "—"}（审计 #${result.audit_seq ?? "—"}）${tail}`);
      await loadIndustrial({force: true});
    } catch (error) {
      toast(`设备操作失败：${error.message}`, "error");
    } finally {
      state.assetBusy = false;
      applyRoleGates();
      renderAssets();
    }
  }

  async function orderAction(orderId, action) {
    if (!orderId || state.orderBusy) return;
    if (!["start", "cancel", "complete"].includes(action)) return;
    const key = `order:${orderId}:${action}`;
    const now = Date.now();
    if (!state.orderArm || state.orderArm.key !== key || state.orderArm.until < now) {
      state.orderArm = {key, until: now + 4000};
      renderAssets();
      setTimeout(() => {
        if (state.orderArm && state.orderArm.key === key) {
          state.orderArm = null;
          renderAssets();
        }
      }, 4100);
      return;
    }
    state.orderArm = null;
    state.orderBusy = true;
    applyRoleGates();
    const labels = {start: "开始工单", cancel: "取消工单", complete: "完成工单"};
    try {
      const body = action === "start"
        ? {}
        : action === "cancel"
          ? {reason: "UI 取消工单"}
          : {note: "UI 完成工单"};
      const result = await api(`/api/v1/maintenance/orders/${encodeURIComponent(orderId)}/${action}`, {
        method: "POST",
        body: JSON.stringify(body),
      });
      if (action === "start") {
        const activated = result.failover?.activated || [];
        let tail = "";
        if (activated.length) tail += `；备机 ${activated.map((a) => a.name || a.id).join("、")} 已自动接管`;
        toast(`工单已开始：${result.order?.title || orderId}（${result.order?.assignee ? `负责人 ${result.order.assignee}` : "未指派"}，审计 #${result.audit_seq ?? "—"}）${tail}`);
      } else if (action === "cancel") {
        toast(`工单已取消：${result.order?.title || orderId}（审计 #${result.audit_seq ?? "—"}）`);
      } else {
        const released = result.failover_released?.length ? `；备机 ${result.failover_released.map((a) => a.name || a.id).join("、")} 已释放` : "";
        toast(`工单已完成：${result.order?.title || orderId}${result.released_asset ? "；资产已恢复运行" : ""}${released}（审计 #${result.audit_seq ?? "—"}）`);
      }
      await loadIndustrial({force: true});
    } catch (error) {
      toast(`${labels[action] || "工单操作"}失败：${error.message}`, "error");
    } finally {
      state.orderBusy = false;
      applyRoleGates();
      renderAssets();
    }
  }

  async function completeOrderAction(orderId) {
    return orderAction(orderId, "complete");
  }

  async function createAssetOrder() {
    if (state.orderBusy) return;
    const assetId = $("#asset-order-asset")?.value || "";
    const titleEl = $("#asset-order-title");
    const title = (titleEl?.value || "").trim();
    if (!assetId || !title) {
      toast("请选择设备并填写工单标题", "error");
      return;
    }
    const priority = $("#asset-order-priority")?.value || "normal";
    const plannedRaw = $("#asset-order-planned")?.value || "24";
    const planned_hours = Number(plannedRaw);
    const assignee = ($("#asset-order-assignee")?.value || "").trim();
    if (!Number.isFinite(planned_hours) || planned_hours < 1 || planned_hours > 8760) {
      toast("计划工时需在 1–8760 小时之间", "error");
      return;
    }
    state.orderBusy = true;
    applyRoleGates();
    try {
      const result = await api(`/api/v1/assets/${encodeURIComponent(assetId)}/orders`, {
        method: "POST",
        body: JSON.stringify({title, priority, assignee, planned_hours}),
      });
      if (titleEl) titleEl.value = "";
      toast(`工单已创建：${result.order?.title || title}（${result.order?.priority_label || "普通"} · 计划 ${fmt(result.order?.planned_hours, 1)}h，审计 #${result.audit_seq ?? "—"}）`);
      await loadIndustrial({force: true});
    } catch (error) {
      toast(`创建工单失败：${error.message}`, "error");
    } finally {
      state.orderBusy = false;
      applyRoleGates();
      renderAssets();
    }
  }

  async function assetEsdAction(action) {
    if (!["trip", "reset"].includes(action) || state.assetEsdBusy || state.assetBusy) return;
    const key = action;
    const now = Date.now();
    if (!state.assetEsdArm || state.assetEsdArm.key !== key || state.assetEsdArm.until < now) {
      state.assetEsdArm = {key, until: now + 4000};
      renderAssets();
      setTimeout(() => {
        if (state.assetEsdArm && state.assetEsdArm.key === key) {
          state.assetEsdArm = null;
          renderAssets();
        }
      }, 4100);
      return;
    }
    state.assetEsdArm = null;
    state.assetEsdBusy = true;
    applyRoleGates();
    try {
      const result = await api("/api/v1/assets/esd", {
        method: "POST",
        body: JSON.stringify({
          action,
          reason: action === "trip" ? "UI 全厂 ESD 停机" : "UI 全厂 ESD 复归",
        }),
      });
      toast(action === "trip"
        ? `全厂 ESD 已触发：${result.affected ?? 0} 台设备进入安全位（审计 #${result.audit_seq ?? "—"}）`
        : `全厂 ESD 已复归：${result.affected ?? 0} 台设备恢复触发前状态（审计 #${result.audit_seq ?? "—"}）`, action === "trip" ? "warn" : undefined);
      await loadIndustrial({force: true});
    } catch (error) {
      toast(`${action === "trip" ? "全厂 ESD 停机" : "全厂 ESD 复归"}失败：${error.message}`, "error");
    } finally {
      state.assetEsdBusy = false;
      applyRoleGates();
      renderAssets();
    }
  }

  async function adjustSpareAction(partId, delta) {
    if (!partId || !delta || state.spareBusy) return;
    const key = `${partId}:${delta}`;
    const now = Date.now();
    if (!state.spareArm || state.spareArm.key !== key || state.spareArm.until < now) {
      state.spareArm = {key, until: now + 4000};
      renderAssets();
      setTimeout(() => {
        if (state.spareArm && state.spareArm.key === key) {
          state.spareArm = null;
          renderAssets();
        }
      }, 4100);
      return;
    }
    state.spareArm = null;
    state.spareBusy = true;
    applyRoleGates();
    try {
      const result = await api(`/api/v1/spare-parts/${encodeURIComponent(partId)}/adjust`, {
        method: "POST",
        body: JSON.stringify({delta: Number(delta), reason: Number(delta) > 0 ? "UI 入库" : "UI 领用"}),
      });
      toast(`备件已更新：${result.part?.name || partId} ${Number(delta) > 0 ? "+" : ""}${delta} → ${fmt(result.part?.on_hand, 1)} ${result.part?.unit || "件"}${result.low_stock ? "（低库存）" : ""}（审计 #${result.audit_seq ?? "—"}）`, result.low_stock ? "warn" : undefined);
      await loadIndustrial({force: true});
    } catch (error) {
      toast(`备件调整失败：${error.message}`, "error");
    } finally {
      state.spareBusy = false;
      applyRoleGates();
      renderAssets();
    }
  }

  async function refreshFieldState() {
    const s = await api("/api/v1/automation/field-state");
    state.fieldState = s;
    renderFieldState();
    return s;
  }

  async function saveFieldPolicy() {
    if (state.fieldBusy) return;
    const policy = $("#field-policy")?.value || "simulation";
    state.fieldBusy = true;
    applyRoleGates();
    try {
      const result = await api("/api/v1/automation/field-control", {
        method: "POST",
        body: JSON.stringify({action: "set_policy", policy, reason: "UI 保存现场策略"}),
      });
      state.fieldState = result;
      renderFieldState();
      toast(`现场策略已保存：${policy}（审计 #${result.audit_seq}）`);
      await loadIndustrial({force: true});
    } catch (error) {
      toast(`保存现场策略失败：${error.message}`, "error");
    } finally {
      state.fieldBusy = false;
      applyRoleGates();
      renderFieldState();
    }
  }

  async function fieldSafetyAction(action) {
    if (state.fieldBusy) return;
    state.fieldBusy = true;
    applyRoleGates();
    try {
      const reason = action === "emergency_stop" ? "UI 急停" : "UI 解除急停";
      const result = await api("/api/v1/automation/field-control", {
        method: "POST",
        body: JSON.stringify({action, reason}),
      });
      state.fieldState = result;
      renderFieldState();
      toast(action === "emergency_stop" ? `现场急停已触发（审计 #${result.audit_seq}）` : `现场急停已解除（审计 #${result.audit_seq}）`);
      await loadIndustrial({force: true});
    } catch (error) {
      toast(`${action === "emergency_stop" ? "急停" : "解除急停"}失败：${error.message}`, "error");
    } finally {
      state.fieldBusy = false;
      applyRoleGates();
      renderFieldState();
    }
  }

  async function writeIndustrial() {
    const point_id = $("#gw-point").value;
    const raw = $("#gw-value").value.trim();
    const value = Number(raw);
    if (!point_id || !raw || !Number.isFinite(value)) { toast("选择设定点并填写有限数值。", "warn"); return; }
    const button = $("#gw-write");
    state.industrial.writing = true;
    button.disabled = true;
    try {
      const result = await api("/api/v1/industrial/write", {
        method: "POST",
        body: JSON.stringify({point_id, value, client_id: "ui-operator", reason: $("#gw-reason").value}),
      });
      state.industrial.last = result.audit;
      const applied = finiteNumber(result.applied_value) ? Number(result.applied_value) : value;
      const point = (state.industrial.points || []).find((item) => item.id === point_id);
      if (point) point.value = applied;
      renderIndustrial();
      const route = result.field_write?.protocol ? ` · ${result.field_write.protocol === "opcua" ? "OPC UA" : "Modbus"}` : "";
      const quantized = Math.abs(applied - value) > 1e-9 ? `（寄存器量化，请求 ${fmt(value, 6)}）` : "";
      toast(`已写入 ${point_id} = ${fmt(applied, 3)}${route}${quantized}，审计 #${result.audit.seq}`);
    } catch (error) {
      toast(`写入失败：${error.message}`, "error");
    } finally {
      state.industrial.writing = false;
      button.disabled = !hasRole("operator");
    }
  }

  async function explainExperiment() {
    if (!state.exp?.id) return;
    const button = $("#ai-explain");
    const box = $("#ai-answer");
    button.disabled = true;
    box.classList.remove("hidden");
    box.textContent = "正在读取评分卡、告警与三本账…";
    try {
      const result = await api("/api/v1/ai/explain", {
        method: "POST",
        body: JSON.stringify({experiment_id: state.exp.id, question: "这组结果最该先处理什么？"}),
      });
      box.textContent = result.answer;
      const degraded = result.degraded === true;
      $("#ai-provider").textContent = `${result.provider} · ${result.model}${degraded ? " · 本地证据降级" : ""} · audit #${result.audit.seq}`;
      $("#ai-provider").title = degraded && result.provider_error ? String(result.provider_error) : "";
    } catch (error) {
      box.textContent = `解读失败：${error.message}`;
    } finally { button.disabled = false; }
  }

  async function loadAiStatus() {
    try {
      const info = await api("/api/v1/ai/status");
      const kindTag = info.provider_kind === "local_model"
        ? " · 本地模型"
        : info.provider_kind === "rules"
          ? " · 本地规则"
          : " · 远端模型";
      const label = `${info.provider} · ${info.model}${kindTag}`;
      const hint = [
        info.note || "",
        info.endpoint ? `端点：${info.endpoint}` : "",
        info.api_key_required ? "需要 API Key" : (info.local_model_configured ? "本地端点无需 API Key" : ""),
        info.fallback ? `回退：${info.fallback}` : "",
      ].filter(Boolean).join("\n");
      for (const id of ["#ai-provider", "#ai-loop-provider"]) {
        const node = $(id);
        if (!node) continue;
        node.textContent = label;
        node.title = hint;
      }
      const statusBox = $("#ai-models-status");
      if (statusBox && info.provider_kind === "rules") {
        statusBox.textContent = "当前：本地规则（未配置模型端点）";
        statusBox.title = hint;
      }
    } catch (_) {}
  }

  async function probeAiModels() {
    const button = $("#ai-probe-model");
    const box = $("#ai-models-status");
    if (button && button.disabled) return;
    if (button) button.disabled = true;
    if (box) box.textContent = "正在探测模型端点…";
    try {
      const info = await api("/api/v1/ai/models");
      if (!info.configured) {
        if (box) {
          box.textContent = "未配置模型端点（当前本地规则）";
          box.title = info.note || "";
        }
        toast("未配置模型端点；设置 AQUAPILOT_LOCAL_MODEL_URL 后可接入本地模型", "warn");
        return;
      }
      const models = Array.isArray(info.models) ? info.models : [];
      if (info.reachable) {
        const kind = info.local ? "本地模型" : "远端模型";
        if (box) {
          box.textContent = `${kind}可达 · ${models.length} 个模型${models.length ? `：${models.slice(0, 4).join("、")}${models.length > 4 ? "…" : ""}` : "（列表为空）"}`;
          box.title = `端点 ${info.endpoint || "—"} · 当前模型 ${info.model}${info.recommended_model ? ` · 推荐 ${info.recommended_model}` : ""}`;
        }
        toast(`${kind}端点可达：${models.length} 个模型`);
      } else {
        if (box) {
          box.textContent = `模型端点不可达${info.error ? ` · ${String(info.error).slice(0, 90)}` : ""}`;
          box.title = String(info.error || "");
        }
        toast("模型端点不可达；运行时将自动回退本地确定性规则", "error");
      }
    } catch (error) {
      if (box) box.textContent = `探测失败：${error.message}`;
      toast(`探测模型失败：${error.message}`, "error");
    } finally {
      if (button) button.disabled = false;
    }
  }


  function aiStageLabel(stage) {
    return ({observe: "观察", estimate: "估计", forecast: "预测", plan: "规划", verify: "护栏校验", execute: "执行", audit: "审计", review: "复盘"})[stage] || stage || "—";
  }

  function aiStepStatusLabel(status) {
    return ({ok: "完成", warning: "告警", blocked: "已拦截", error: "失败", skipped: "跳过"})[status] || String(status || "—");
  }

  function aiStepStatusClass(status) {
    return ({ok: "ok", warning: "warning", blocked: "blocked", error: "error", skipped: "skipped"})[status] || "";
  }

  function aiSourceLabel(source) {
    return ({llm: "远端 LLM", "local-policy": "本地确定性策略", "local-fallback": "LLM 不可用 · 本地回退", "local-guardrail-fallback": "护栏拦截 · 本地回退", hold: "保持当前控制"})[source] || source || "—";
  }

  function aiActionText(control, previous, target, multiControl, strategy) {
    const labels = {do_setpoint: "好氧区 DO 设定", internal_recirc: "内回流比", ras_ratio: "RAS 回流比", was_ratio: "WAS 排放比", pac_dose: "PAC 投加量"};
    if (strategy && typeof strategy === "object") {
      const name = strategy.name || "自动实验策略";
      const c = strategy.controls || {};
      return `${name}（DO ${fmt(c.do_setpoint, 2)} · 内回流 ${fmt(c.internal_recirc, 2)} · RAS ${fmt(c.ras_ratio, 2)} · WAS ${fmt(c.was_ratio, 3)} · PAC ${fmt(c.pac_dose, 1)}）`;
    }
    if (multiControl && typeof multiControl === "object") {
      return `MPC 多变量协同（DO ${fmt(multiControl.do_setpoint, 2)} · 内回流 ${fmt(multiControl.internal_recirc, 2)} · RAS ${fmt(multiControl.ras_ratio, 2)} · WAS ${fmt(multiControl.was_ratio, 3)} · PAC ${fmt(multiControl.pac_dose, 1)}）`;
    }
    if (!control) return "保持当前控制";
    const name = labels[control] || control;
    if (previous == null || target == null) return name;
    return `${name} ${fmt(previous, 3)} → ${fmt(target, 3)}`;
  }

  function updateAiStartLabel() {
    const btn = $("#ai-start");
    if (!btn) return;
    const cycles = Math.max(1, Math.min(96, Math.round(num($("#ai-cycles")?.value, 24))));
    btn.textContent = state.aiBusy ? "启动中…" : `启动 ${cycles} 周期闭环`;
  }

  function renderAiCycleList() {
    const list = state.aiCycles || [];
    const el = $("#ai-cycle-list");
    if (!el) return;
    const tag = $("#ai-cycle-tag");
    if (tag) tag.textContent = list.length ? `共 ${list.length} 条` : "—";
    if (!list.length) {
      el.innerHTML = `<div class="empty">还没有闭环记录<small>设好周期和边界后点上方“启动”</small></div>`;
      return;
    }
    el.innerHTML = list.map((item) => `
      <button class="queue-item ${item.id === state.aiCycleId ? "active" : ""}" type="button" data-ai-cycle="${esc(item.id)}">
        <span class="q-name" title="${esc(item.name)}">${esc(item.name)}</span>
        <span class="q-time">${Number(item.cycles_completed) || 0}/${Number(item.cycles_requested) || 0}</span>
        <span class="status-pill ${statusClass(item.status)}" data-status="${esc(item.status)}" title="原始状态：${esc(item.status)}"><span class="dot"></span><span>${esc(statusLabel(item.status))}</span></span>
      </button>`).join("");
  }

  async function loadAiCycles(options = {}) {
    try {
      const data = await api("/api/v1/ai/cycles?limit=20");
      const items = Array.isArray(data.items) ? data.items : [];
      state.aiCycles = items;
      if (state.aiCycleId && !items.some((item) => item.id === state.aiCycleId)) {
        state.aiCycleId = items[0]?.id || null;
        state.aiDetail = null;
        state.aiDetailId = null;
        state.aiViewCycle = null;
      }
      if (!state.aiCycleId && items.length) {
        state.aiCycleId = items[0].id;
        state.aiDetail = null;
        state.aiDetailId = null;
        state.aiViewCycle = null;
      }
      renderAiCycleList();
      if (state.tab !== "ai" || options.quiet) return;
      if (state.aiCycleId && (!state.aiDetail || state.aiDetail.id !== state.aiCycleId)) {
        await loadAiDetail(state.aiCycleId);
      }
    } catch (error) {
      const el = $("#ai-cycle-list");
      if (el) el.innerHTML = `<div class="empty">读取失败<small>${esc(error.message)}</small></div>`;
    }
  }

  async function selectAiCycle(id) {
    if (!id) return;
    state.aiCycleId = id;
    state.aiDetail = null;
    state.aiDetailId = null;
    state.aiViewCycle = null;
    state.aiFollowLatest = true;
    renderAiCycleList();
    await loadAiDetail(id);
  }

  async function loadAiDetail(id) {
    if (!id) return;
    if (state.aiPollTimer) { clearTimeout(state.aiPollTimer); state.aiPollTimer = null; }
    const seq = ++state.aiDetailSeq;
    try {
      const data = await api(`/api/v1/ai/cycles/${encodeURIComponent(id)}`);
      if (seq !== state.aiDetailSeq || state.aiCycleId !== id) return;
      if (state.aiDetailId !== id) {
        state.aiDetailId = id;
        state.aiViewCycle = null;
        state.aiFollowLatest = true;
      }
      state.aiDetail = data;
      const total = Math.max(1, Number(data.cycles_completed) || 0);
      if (state.aiViewCycle == null || state.aiFollowLatest || state.aiViewCycle > total) state.aiViewCycle = total;
      renderAiDetail();
      if (state.tab === "ai" && state.aiSub === "graph" && state.graphCy) renderKnowledgeGraph();
      if (data.status === "running") {
        if (state.tab === "ai") state.aiPollTimer = setTimeout(() => loadAiDetail(id), 2200);
      } else {
        loadAiCycles({quiet: true});
      }
    } catch (error) {
      const detail = $("#ai-detail");
      if (detail && seq === state.aiDetailSeq) {
        $("#ai-replay-empty")?.classList.remove("hidden");
        detail.classList.add("hidden");
        $("#ai-replay-empty").innerHTML = `读取决策链失败：${esc(error.message)}`;
      }
    }
  }

  function aiStepSummary(step) {
    const ev = (step && step.evidence) || {};
    switch (step.stage) {
      case "observe": {
        const outcome = ev.outcome || {};
        const tail = outcome.feasible ? "满足目标" : `越界：${(outcome.violations || []).join("；") || "—"}`;
        return `流量系数 ${fmt(ev.flow_factor, 3)} · 曝气负荷 ${fmt(outcome.aeration_load, 0)} · ${tail}`;
      }
      case "estimate": {
        const faults = Array.isArray(ev.faults) ? ev.faults : [];
        const parts = [`方法：${ev.method || "—"}`, `数据质量 ${fmt(ev.data_quality_score, 1)}/100`, `不确定度 ${fmt(ev.uncertainty_pct, 3)}%`];
        if (ev.auto_execution_allowed === false) {
          const names = faults.map((f) => `${f.sensor_label || f.sensor || "传感器"} ${f.label || f.kind || "异常"}`);
          parts.push(`已降级：${names.join("、") || "估计不确定度超限"} · 自动执行已阻止`);
        } else if (ev.auto_execution_allowed === true) {
          parts.push(`隐藏状态误差 ${fmt(ev.max_hidden_state_error_pct, 2)}% · 自动执行门槛通过`);
        }
        return parts.join(" · ");
      }
      case "forecast":
        return `预测窗口 ${fmt(ev.horizon_min, 0)} 分钟；预测成本 ${fmt(ev.predicted?.cost, 5)}。`;
      case "plan":
        return `候选 ${(ev.candidates || []).length} 个 · 可行 ${(ev.feasible_indexes || []).length} 个 · 来源 ${aiSourceLabel(ev.selection_source)} · 选中 #${ev.selected_index ?? "—"}`;
      case "verify":
        return `护栏：${ev.guardrail?.passed ? "全部通过" : "未通过"}${ev.fallback_used ? "；已回退到本地可行候选" : ""}`;
      case "execute":
        return `执行：${ev.executed ? "是（仿真内）" : "否"} · 写入现场：否${ev.error ? ` · 错误：${ev.error}` : ""}`;
      case "audit":
        return `审计序号 ${ev.audit_seq ?? "—"} · 哈希 ${String(ev.audit_hash || "—").slice(0, 18)}…`;
      case "review":
        return String(ev.review || step.reason || "—");
      default:
        return "";
    }
  }

  function renderAiDetail() {
    const d = state.aiDetail;
    const detail = $("#ai-detail");
    const empty = $("#ai-replay-empty");
    if (!d || !detail) return;
    const s = d.summary && typeof d.summary === "object" ? d.summary : {};
    renderAiPlan(s.task_plan || state.aiPlanPreview, s.task_plan ? "cycle" : "preview");
    const req = d.request && typeof d.request === "object" ? d.request : {};
    const goal = req.goal || s.goal || {};
    const limits = goal.effluent_limits || {};
    const completed = Math.max(0, Number(d.cycles_completed) || 0);
    const total = Math.max(1, completed);
    const view = Math.min(total, Math.max(1, Number(state.aiViewCycle) || total));
    state.aiViewCycle = view;
    const steps = (d.steps || []).filter((step) => Number(step.cycle) === view);
    const cs = (s.cycle_summaries || []).find((item) => Number(item.cycle) === view);
    const degraded = d.degraded === true || s.degraded === true;
    const running = d.status === "running";
    const modeLabel = ({auto: "自动执行", advise: "只给建议", explain: "只做解释"})[d.mode] || d.mode || "—";
    const providerBadge = degraded
      ? `<span class="ai-badge warn" title="${esc(s.fallback_reason || "远端 LLM 不可用，已自动回退本地策略")}">已降级 · 本地策略</span>`
      : d.provider === "local-policy"
        ? `<span class="ai-badge">本地确定性策略</span>`
        : `<span class="ai-badge good">远端 LLM</span>`;
    const cap = goal.aeration_cap;
    const goalText = `目标：${goal.name || "GB18918 一级 A"} · COD≤${fmt(limits.cod ?? 50, 0)} / SS≤${fmt(limits.ss ?? 10, 0)} / NH4-N≤${fmt(limits.nh4_n ?? 5, 1)} / TN≤${fmt(limits.tn ?? 15, 1)} / TP≤${fmt(limits.tp ?? 0.5, 2)}${cap ? ` · 曝气负荷≤${fmt(cap, 0)}` : ""}`;
    const cycleOptions = Array.from({length: total}, (_, index) => {
      const value = index + 1;
      return `<option value="${value}" ${value === view ? "selected" : ""}>第 ${value} 周期${running && value === total && completed === 0 ? "（进行中）" : ""}</option>`;
    }).join("");
    const stats = running && !s.cycles_completed
      ? `<div class="ai-stats"><div class="ai-stat"><span>运行进度</span><b>${completed}<small>/${esc(d.cycles_requested)} 周期</small></b></div><div class="ai-stat"><span>当前阶段</span><b>${esc(aiStageLabel(steps[steps.length - 1]?.stage))}</b></div><div class="ai-stat"><span>执行边界</span><b>仅仿真</b></div></div>`
      : `<div class="ai-stats">
          <div class="ai-stat"><span>周期</span><b>${completed}<small>/${esc(d.cycles_requested)}</small></b></div>
          <div class="ai-stat"><span>已执行动作</span><b>${s.executed_actions ?? "—"}<small>${s.field_write ? "含现场写入" : "仿真内"}</small></b></div>
          <div class="ai-stat"><span>控制变更</span><b>${s.control_changes ?? "—"}<small>次</small></b></div>
          <div class="ai-stat"><span>护栏拦截</span><b>${s.guardrail_blocks ?? 0}<small>回退 ${s.guardrail_fallbacks ?? 0}</small></b></div>
          <div class="ai-stat"><span>越界执行</span><b>${s.zero_violation_execution === false ? "—" : "0"}<small>${s.zero_violation_execution === false ? "需复核" : "通过"}</small></b></div>
          <div class="ai-stat"><span>降级回退</span><b>${s.fallback_cycles ?? 0}<small>LLM · 估计保护 ${s.estimation_blocks ?? 0} 次</small></b></div>
          <div class="ai-stat"><span>MPC 联动</span><b>${s.mpc_executed ?? 0}<small>执行 / 生成 ${s.mpc_candidates_generated ?? 0}</small></b></div>
          ${s.strategy_adopted || s.strategy_candidates_generated != null ? `<div class="ai-stat" title="${s.strategy_adopted ? esc(s.strategy_adopted.name || "") : ""}"><span>自动实验策略</span><b>${s.strategy_executed ?? 0}<small>执行 / 生成 ${s.strategy_candidates_generated ?? 0}${s.strategy_adopted ? " · 已采纳" : ""}</small></b></div>` : ""}
          ${s.field_execution ? `<div class="ai-stat" title="${esc(s.field_execution.gateway_note || "")}"><span>现场写入 · ${esc(s.field_execution.effective_policy || "simulation")}</span><b>${s.field_execution.writes_applied ?? 0}<small>点 · 拦截 ${s.field_execution.blocked_cycles ?? 0}${s.field_execution.safe_hold_latched ? " · 安全保持" : ""}${s.field_execution.runtime_emergency_stop_at_start ? " · 急停" : ""}</small></b></div>` : ""}
        </div>`;
    let cycleBlock = "";
    if (cs) {
      const base = cs.baseline || {};
      const outcome = cs.outcome || {};
      cycleBlock = `<div class="ai-cycle-summary">
        <div class="row"><strong>第 ${view} 周期快照</strong><span>${base.feasible ? "基线达标" : `基线越界：${(base.violations || []).join("；") || "—"}`}</span></div>
        <div class="row"><strong>动作：</strong>${esc(aiActionText(cs.control, cs.previous_value, cs.target_value, cs.multi_control, cs.strategy))}</div>
        ${cs.estimation_blocked ? `<div class="row"><strong>状态估计：</strong>检测到传感器故障或置信度不足，禁止自动执行并保持当前控制</div>` : ""}
        <div class="row"><strong>来源：</strong>${esc(aiSourceLabel(cs.selection_source))}${cs.llm_used ? " · LLM 选择" : ""}${cs.degraded ? " · 已降级" : ""} · ${cs.executed ? (cs.field_write ? "已执行（含现场写入）" : "已执行（仿真内）") : (cs.field_execution?.blocked ? `现场拦截：${esc(cs.field_execution.status || "blocked")}` : "未执行")}</div>
        ${cs.field_execution && cs.field_execution.policy !== "simulation" ? `<div class="row"><strong>现场执行：</strong>${esc(cs.field_execution.policy)} · ${esc(cs.field_execution.status)}${cs.field_execution.blocked ? ` · 未写现场（${esc((cs.field_execution.note || "").slice(0, 90))}）` : (cs.field_execution.field_write ? ` · 已写 ${cs.field_execution.commands?.length ?? 0} 点（${cs.field_execution.gateway?.simulated ? "模拟网关" : "真实网关"}）` : " · 未写现场")}</div>` : ""}
        <div class="row"><strong>结果：</strong>COD ${fmt(outcome.cod, 2)} / BOD5 ${fmt(outcome.bod, 2)} / SS ${fmt(outcome.ss, 2)} / NH4-N ${fmt(outcome.nh4_n, 2)} / TN ${fmt(outcome.tn, 2)} / TP ${fmt(outcome.tp, 3)} · 曝气负荷 ${fmt(outcome.aeration_load, 0)}</div>
      </div>`;
    }
    const stepCards = steps.length
      ? steps.map((step, index) => {
          const detailText = aiStepSummary(step);
          const raw = JSON.stringify({action: step.action, evidence: step.evidence}, null, 2);
          return `<div class="ai-step">
            <div class="ai-step-top">
              <span class="ai-step-no">${index + 1}</span>
              <span class="ai-step-title">${esc(aiStageLabel(step.stage))}</span>
              <span class="ai-step-status ${aiStepStatusClass(step.status)}">${esc(aiStepStatusLabel(step.status))}</span>
            </div>
            <div class="ai-step-reason">${esc(step.reason || "—")}</div>
            <div class="ai-step-detail">${esc(detailText)}</div>
            <details><summary>查看证据 JSON</summary><pre>${esc(raw)}</pre></details>
          </div>`;
        }).join("")
      : `<div class="empty">这一周期还没有步骤记录<small>${running ? "闭环正在运行，稍后自动刷新" : "步骤数据为空"}</small></div>`;
    empty?.classList.add("hidden");
    detail.classList.remove("hidden");
    detail.innerHTML = `
      <div class="ai-head">
        <div>
          <strong>${esc(d.name)}</strong>
          <div class="ai-goal" style="margin-top:8px">${esc(goalText)}</div>
        </div>
        <div class="ai-head-meta">
          <span class="status-pill ${statusClass(d.status)}" data-status="${esc(d.status)}" title="原始状态：${esc(d.status)}"><span class="dot"></span><span>${esc(statusLabel(d.status))}</span></span>
          <span class="ai-badge">${esc(modeLabel)}</span>
          ${providerBadge}
          <span class="ai-badge mono">${esc(d.provider)} · ${esc(d.model)}</span>
        </div>
      </div>
      ${stats}
      ${degraded ? `<div class="ai-goal">降级原因：${esc(s.fallback_reason || "远端 LLM 超时或不可用，已自动回退本地确定性策略；闭环未中断。")}</div>` : ""}
      ${d.error ? `<div class="ai-goal">失败原因：${esc(d.error)}</div>` : ""}
      <div class="ai-cycle-nav">
        <button class="btn ghost" type="button" data-ai-step="-1" ${view <= 1 ? "disabled" : ""}>← 上一周期</button>
        <select id="ai-cycle-select" class="control" aria-label="选择回放周期">${cycleOptions}</select>
        <button class="btn ghost" type="button" data-ai-step="1" ${view >= total ? "disabled" : ""}>下一周期 →</button>
        <button class="btn ghost" type="button" data-ai-latest>最新周期</button>
        <span class="hint" style="margin:0">${running ? `运行中 ${completed}/${esc(d.cycles_requested)}` : `共 ${completed} 个周期 · 每周期 8 个阶段`}</span>
      </div>
      ${cycleBlock}
      <div class="ai-cycle-steps" style="display:flex;flex-direction:column;gap:10px">${stepCards}</div>`;
    const replayTag = $("#ai-replay-tag");
    if (replayTag) replayTag.textContent = `第 ${view} 周期 · ${steps.length} 步`;
  }

  const AI_SCENARIO_LABELS = {normal: "正常", storm: "暴雨", low_temp: "低温", shock_load: "冲击负荷", fan_fault: "风机故障"};
  function scenarioLabel(value) { return AI_SCENARIO_LABELS[value] || value; }

  const AI_FAULT_SPECS = {
    do_stuck: [{sensor: "do", kind: "stuck", start_min: 240}],
    nh4_drift: [{sensor: "nh4_n", kind: "drift", start_min: 240, end_min: 480, magnitude: 8}],
    cod_offline: [{sensor: "cod", kind: "offline", start_min: 300}],
    compound: [
      {sensor: "do", kind: "stuck", start_min: 240},
      {sensor: "nh4_n", kind: "drift", start_min: 240, end_min: 480, magnitude: 8},
      {sensor: "cod", kind: "offline", start_min: 540},
    ],
  };

  function aiFaultSpecs(value) {
    return AI_FAULT_SPECS[value] || [];
  }

  function readAiFormRequest() {
    const cycles = Math.max(1, Math.min(96, Math.round(num($("#ai-cycles")?.value, 24))));
    const cycleMin = Math.max(1, Math.min(720, num($("#ai-cycle-min")?.value, 60)));
    const warmupMin = Math.max(0, Math.min(10080, num($("#ai-warmup-min")?.value, 1440)));
    const capRaw = num($("#ai-aeration-cap")?.value, 48000);
    const mode = $("#ai-mode")?.value || "auto";
    let name = ($("#ai-name")?.value || "").trim();
    if (!name || /^GB18918 一级 A · \d+ 周期$/.test(name)) name = `GB18918 一级 A · ${cycles} 周期`;
    const faultKey = $("#ai-faults")?.value || "none";
    const sensorFaults = aiFaultSpecs(faultKey);
    const scenario = $("#ai-scenario")?.value || "normal";
    const mpcEnabled = ($("#ai-mpc")?.value || "on") !== "off";
    const fieldPolicy = $("#ai-field-policy")?.value || "";
    const fieldFault = $("#ai-field-fault")?.value || "none";
    const body = {
      name,
      model: "asm2d",
      mode,
      cycles,
      cycle_min: cycleMin,
      warmup_min: warmupMin,
      goal: {name: "GB18918 一级 A + 曝气负荷上限", ...(capRaw > 0 ? {aeration_cap: capRaw} : {aeration_cap: null})},
      disturbance_amplitude: 0.08,
      sensor_faults: sensorFaults,
      scenario,
      mpc_enabled: mpcEnabled,
      field_fault: fieldFault,
    };
    if (fieldPolicy) body.field_policy = fieldPolicy;
    return {name, cycles, cycleMin, warmupMin, capRaw, mode, faultKey, sensorFaults, scenario, mpcEnabled, fieldPolicy, fieldFault, body};
  }

  const PLAN_STATUS_LABELS = {
    planned: "预检计划",
    planned_degraded: "预检阻断 · 安全保持",
    running: "执行中",
    completed: "已完成",
    partial: "部分完成",
    degraded_safe_hold: "降级 · 安全保持",
  };
  const PLAN_MILESTONE_LABELS = {pending: "待执行", active: "进行中", done: "完成", blocked: "阻断", warning: "需复核", skipped: "跳过"};
  const PLAN_TRIGGER_LABELS = {
    guard_untrusted: "EKF 守护阻断",
    no_feasible_candidate: "无可行候选",
    guardrail_blocked: "护栏拦截回退",
    llm_degraded: "LLM 降级回退",
    objective_met: "目标达成",
    goal_violated: "目标未达成 · 安全保持",
  };
  function aiPlanTriggerLabel(value) { return PLAN_TRIGGER_LABELS[value] || value || "重规划"; }

  function renderAiPlan(plan, source) {
    const body = $("#ai-plan-body");
    const stateEl = $("#ai-plan-state");
    const meta = $("#ai-plan-meta");
    if (!body) return;
    if (!plan || !Array.isArray(plan.milestones) || !plan.milestones.length) {
      body.innerHTML = `<div class="empty">等待生成任务计划…</div>`;
      if (stateEl) stateEl.textContent = "—";
      return;
    }
    const status = plan.status || "planned";
    const ms = plan.milestones;
    const adapts = Array.isArray(plan.adaptations) ? plan.adaptations : [];
    const checklist = Array.isArray(plan.objective_checklist) ? plan.objective_checklist : [];
    const rules = Array.isArray(plan.replan_rules) ? plan.replan_rules : [];
    const done = ms.filter((item) => ["done", "skipped"].includes(item.status)).length;
    const pct = Math.max(0, Math.min(100, Number(plan.progress_pct) || 0));
    const statusTone = ["completed"].includes(status) ? "good" : ["degraded_safe_hold", "planned_degraded", "partial"].includes(status) ? "warn" : "";
    if (stateEl) {
      stateEl.textContent = PLAN_STATUS_LABELS[status] || status;
      stateEl.className = `ai-badge ${statusTone}`.trim();
    }
    if (meta) {
      meta.textContent = source === "preview"
        ? "预检预览 · 确定性内核生成 · LLM 只做候选选择与解释"
        : `第 ${Number(plan.cycles_completed) || 0}/${Number(plan.cycles_requested) || "—"} 周期 · 状态由确定性证据更新`;
    }
    const stepsHtml = ms.map((item) => {
      const cls = ["done", "active", "warning", "blocked", "skipped"].includes(item.status) ? item.status : "pending";
      const label = PLAN_MILESTONE_LABELS[item.status] || item.status || "待执行";
      return `<div class="plan-step ${cls}" title="${esc(item.acceptance || "")}">
        <div class="plan-step-top"><span class="plan-step-id">${esc(item.id || "")}</span><span class="plan-step-status">${esc(label)}</span></div>
        <b>${esc(item.title || "")}</b>
        <small>${esc(item.detail || "")}</small>
      </div>`;
    }).join("");
    const eventsHtml = adapts.length
      ? `<div class="plan-events"><strong>重规划 / 安全事件 · ${adapts.length} 条</strong>${adapts.slice(-4).map((item) => `<div class="plan-event ${esc(item.severity || "info")}">
          <b>${Number(item.cycle) > 0 ? `C${esc(item.cycle)}` : "预检"} · ${esc(aiPlanTriggerLabel(item.trigger))}</b><span>${esc(item.action || "")}</span>
          <small>${esc(item.detail || "")}</small>
        </div>`).join("")}</div>`
      : "";
    const checkHtml = checklist.length
      ? `<div class="plan-check">${checklist.map((item) => {
          const decimals = item.metric === "TP" ? 3 : item.metric === "曝气负荷 Σ(V·KLa)" ? 0 : 2;
          return `<span class="${item.passed ? "ok" : "bad"}">${esc(item.metric || "")} ${item.actual == null ? "—" : fmt(item.actual, decimals)} / ${item.target == null ? "—" : fmt(item.target, decimals)} ${item.passed ? "✓" : "✗"}</span>`;
        }).join("")}</div>`
      : "";
    const nextActions = Array.isArray(plan.next_actions) ? plan.next_actions : [];
    const detailsHtml = `<details class="plan-details"><summary>查看目标边界、${rules.length} 条重规划规则与下一步动作</summary>
      <div class="plan-detail-grid">
        <div><strong>目标边界</strong><p>${esc(plan.objective?.acceptance || "")}</p></div>
        <div><strong>下一步动作</strong><ul>${nextActions.map((text) => `<li>${esc(text)}</li>`).join("") || "<li>—</li>"}</ul></div>
        <div><strong>重规划规则</strong><ul>${rules.map((rule) => `<li><b>${esc(aiPlanTriggerLabel(rule.trigger))}</b>（${esc(rule.priority || "P1")}）：${esc(rule.condition || "")} → ${esc(rule.action || "")}</li>`).join("")}</ul></div>
        <div><strong>执行边界</strong><p>${esc(plan.safety_envelope?.hard_boundary_note || "")}</p><p>${esc(plan.safety_envelope?.field_gate_note || "")}</p></div>
      </div>
    </details>`;
    body.innerHTML = `
      <div class="plan-overview">
        <div class="plan-progress"><div class="plan-progress-head"><span>里程碑进度</span><b>${fmt(pct, 1)}%</b></div><div class="plan-bar"><i style="width:${pct}%"></i></div></div>
        <div class="plan-kpi"><span>已完成里程碑</span><b>${done}/${ms.length}</b></div>
        <div class="plan-kpi"><span>当前里程碑</span><b>${esc(plan.current_milestone || "—")}</b></div>
        <div class="plan-kpi"><span>重规划 / 安全事件</span><b>${adapts.length}</b></div>
      </div>
      <div class="plan-rail">${stepsHtml}</div>
      ${checkHtml}
      ${eventsHtml}
      ${detailsHtml}`;
  }

  async function loadAiPlanPreview(options = {}) {
    const body = $("#ai-plan-body");
    if (!body) return;
    if (!options.force && state.aiDetail?.summary?.task_plan) {
      renderAiPlan(state.aiDetail.summary.task_plan, "cycle");
      return;
    }
    if (!hasRole("operator")) {
      // POST /api/v1/ai/plan/preview is operator-only; guests/read-only roles must not fire a 401 POST.
      body.innerHTML = `<div class="empty">任务计划预检需要 operator 角色<small>登录 / 切换为可操作账号后自动加载；游客只读可先查看知识图谱与闭环回放。</small></div>`;
      return;
    }
    const seq = ++state.aiPlanSeq;
    try {
      const form = readAiFormRequest();
      const res = await api("/api/v1/ai/plan/preview", {method: "POST", body: JSON.stringify(form.body)});
      if (seq !== state.aiPlanSeq) return;
      state.aiPlanPreview = res.plan || null;
      if (!state.aiDetail?.summary?.task_plan) renderAiPlan(res.plan, "preview");
    } catch (error) {
      if (seq !== state.aiPlanSeq) return;
      if (!state.aiDetail?.summary?.task_plan) body.innerHTML = `<div class="empty">任务计划预览不可用：${esc(error.message)}</div>`;
    }
  }

  async function startAiCycle() {
    if (state.aiBusy) return;
    state.aiBusy = true;
    applyRoleGates();
    try {
      const form = readAiFormRequest();
      const {cycles, mode, scenario, mpcEnabled, fieldPolicy, body} = form;
      const nameInput = $("#ai-name");
      if (!nameInput?.value || /^GB18918 一级 A · \d+ 周期$/.test(nameInput.value.trim())) {
        if (nameInput) nameInput.value = form.name;
      }
      const created = await api("/api/v1/ai/cycles", {method: "POST", body: JSON.stringify(body)});
      state.aiCycleId = created.id;
      state.aiDetail = null;
      state.aiDetailId = null;
      state.aiViewCycle = null;
      state.aiFollowLatest = true;
      await loadAiCycles({quiet: true});
      await loadAiDetail(created.id);
      const fieldLabel = fieldPolicy ? ({simulation: "仅仿真", read_only: "只读检查", dry_run: "影子 dry-run", auto_with_guardrails: "安全包络自动写", manual_confirm: "人工确认"})[fieldPolicy] || fieldPolicy : "跟随现场策略";
      toast(`AI 闭环已启动：${cycles} 个周期${scenario !== "normal" ? `（${scenarioLabel(scenario)}）` : ""}${mpcEnabled ? " · MPC 联动" : " · 单变量基线"} · ${fieldLabel}`);
    } catch (error) {
      toast(`启动 AI 闭环失败：${error.message}`, "error");
    } finally {
      state.aiBusy = false;
      applyRoleGates();
    }
  }

  /* ---------- state estimation ---------- */
  const EST_SCENARIO_DESC = {
    clean: "无故障对照：6 个在线通道都带测量噪声，EKF 正常融合并允许仿真内自动执行。",
    do_stuck: "从 240 min 起把 DO 仪表冻结在故障前的最后一个读数；应检出卡死并隔离 DO 通道。",
    nh4_drift: "从 240 min 起 NH4-N 读数在 240 分钟内线性漂移 +8 mg/L，之后保持偏置；残差门控应把该通道判为漂移/偏置。",
    cod_offline: "从 300 min 起 COD 仪表连续无读数；连续 2 个采样缺测后判为掉线并隔离。",
    ss_out_of_range: "从 240 min 起 SS 读数变成 99999 mg/L，越出物理范围；立刻隔离该读数。",
    cod_bias: "从 240 min 起 COD 读数叠加 +300 mg/L 恒定偏置；通过 COD/BOD/SS 冗余关系触发残差门控。",
    compound: "同时注入 DO 卡死、NH4-N 漂移与 COD 掉线；预期 3 个通道被隔离、自动执行被阻止、当前控制保持不变。",
  };
  const EST_STATUS_LABELS = {ok: "正常", missing: "缺测", suspect: "可疑", stuck: "卡死", offline: "掉线", out_of_range: "越界", duplicate_timestamp: "重复时间戳", drift_or_bias: "漂移/偏置", faulty: "故障"};
  const EST_STRATEGY_LABELS = {normal_simulation: "正常仿真闭环", degraded_hold_current: "降级 · 保持当前控制"};
  const EST_DIAG_ACTION_LABELS = {inspect_or_replace_sensor_and_verify_with_grab_sample: "检查或更换仪表，并用实验室比对确认"};
  const EST_SOFT_ORDER = ["cod", "bod", "ss", "nh4_n", "no3_n", "do", "tn", "x_bh", "x_ba", "xs"];
  const EST_SENSOR_FOR_KEY = {cod: "cod", bod: "bod", ss: "ss", nh4_n: "nh4_n", no3_n: "no3_n", do: "do"};
  const EST_CHART_LABELS = {nh4_n: "NH4-N", do: "DO", cod: "COD", ss: "SS", no3_n: "NO3-N", bod: "BOD5"};

  // The backend derives default fault windows from the scenario name; shorter
  // runs would be rejected by 422 validation before the EKF ever runs.
  // cod_offline starts at 300 min and compound's offline fault starts at 540 min;
  // the backend requires end_min > start_min, so those need a strictly longer run (next 60-min step).
  const EST_SCENARIO_MIN_DURATION = {clean: 300, do_stuck: 300, nh4_drift: 480, cod_offline: 360, ss_out_of_range: 300, cod_bias: 300, compound: 600};
  function estScenarioMinDuration(scenario) { return EST_SCENARIO_MIN_DURATION[scenario] || 300; }

  function updateEstScenarioUI() {
    const select = $("#est-scenario");
    const desc = $("#est-scenario-desc");
    if (!select) return;
    if (desc) desc.textContent = EST_SCENARIO_DESC[select.value] || "—";
    const minDur = estScenarioMinDuration(select.value);
    const duration = $("#est-duration");
    const hint = $("#est-duration-hint");
    if (duration) duration.min = String(minDur);
    if (hint) {
      hint.textContent = minDur > 300 ? `该工况最短 ${minDur} 分钟（故障窗口需完整落在仿真时长内）` : "当前工况最短 300 分钟";
      hint.classList.remove("is-warn");
    }
    const name = $("#est-name");
    if (name && (!name.value.trim() || /^EKF 状态估计 · /.test(name.value))) {
      name.value = `EKF 状态估计 · ${select.selectedOptions?.[0]?.textContent || select.value}`;
    }
  }

  function estStatusLabel(status) { return EST_STATUS_LABELS[status] || status || "—"; }
  function estConfidenceLabel(level) { return ({high: "高", medium: "中", low: "低"})[level] || level || "—"; }

  function estStatusBadge(status) {
    const critical = ["stuck", "offline", "out_of_range", "drift_or_bias", "faulty"].includes(status);
    const cls = status === "ok" ? "good" : critical ? "bad" : "warn";
    return `<span class="ai-badge ${cls}">${esc(estStatusLabel(status))}</span>`;
  }

  function renderEstimationRuns() {
    const el = $("#est-list");
    const tag = $("#est-list-tag");
    if (!el) return;
    const items = state.estRuns || [];
    if (tag) tag.textContent = items.length ? `共 ${items.length} 条` : "—";
    if (!items.length) {
      el.innerHTML = `<div class="empty">还没有状态估计记录<small>选一个工况后点上方「运行 EKF 状态估计」</small></div>`;
      return;
    }
    el.innerHTML = items.map((item) => {
      const s = item.summary || {};
      const allowed = s.auto_execution_allowed === true;
      return `<button class="queue-item ${item.id === state.estRunId ? "active" : ""}" type="button" data-est-run="${esc(item.id)}">
        <span class="q-name" title="${esc(item.name)}">${esc(item.name)}</span>
        <span class="ai-badge ${allowed ? "good" : "bad"}">${allowed ? "可信 · 可仿真执行" : "已降级 · 禁止执行"}</span>
        <span class="q-time">${esc(s.fault_count ?? 0)} 故障 · ${fmt(s.data_quality_score, 0)} 分</span>
      </button>`;
    }).join("");
  }

  function estDefaultChartKey(summary) {
    const faulty = Array.isArray(summary?.faulty_sensors) ? summary.faulty_sensors : [];
    for (const key of ["nh4_n", "do", "cod", "ss", "no3_n", "bod"]) {
      if (faulty.includes(key)) return key;
    }
    return "cod";
  }

  function estChartSvg(series, key) {
    const rows = Array.isArray(series) ? series : [];
    if (!rows.length) return `<div class="chart-empty">暂无序列数据</div>`;
    const sensorKey = ["cod", "bod", "ss", "nh4_n", "no3_n", "do"].includes(key) ? key : null;
    const points = rows.map((row) => {
      const est = row.estimates && row.estimates[key];
      const sensor = sensorKey && row.sensors ? row.sensors[sensorKey] : null;
      const raw = sensor && ["ok", "suspect"].includes(sensor.status) && Number.isFinite(Number(sensor.raw)) ? Number(sensor.raw) : null;
      return {
        t: Number(row.time_min) || 0,
        est: est && Number.isFinite(Number(est.value)) ? Number(est.value) : null,
        raw,
      };
    });
    const values = [];
    points.forEach((point) => {
      if (point.est != null) values.push(point.est);
      if (point.raw != null) values.push(point.raw);
    });
    if (!values.length) return `<div class="chart-empty">暂无数据</div>`;
    let min = Math.min(...values);
    let max = Math.max(...values);
    if (max - min < 1e-6) { max += 1; min -= 1; }
    else { const pad = (max - min) * 0.12; max += pad; min -= pad; }
    const times = points.map((point) => point.t);
    const t0 = Math.min(...times);
    const t1 = Math.max(...times) || 1;
    const W = 720, H = 240, L = 56, R = 18, T = 24, B = 32;
    const x = (t) => L + ((t - t0) / Math.max(t1 - t0, 1e-9)) * (W - L - R);
    const y = (value) => T + ((max - value) / (max - min)) * (H - T - B);
    const pathFor = (field) => points
      .filter((point) => point[field] != null)
      .map((point, index) => `${index ? "L" : "M"}${x(point.t).toFixed(1)} ${y(point[field]).toFixed(1)}`)
      .join(" ");
    const grid = [0, 0.5, 1].map((fraction) => {
      const value = min + (max - min) * fraction;
      const yy = y(value);
      return `<line x1="${L}" y1="${yy.toFixed(1)}" x2="${W - R}" y2="${yy.toFixed(1)}" stroke="#dfe4da" stroke-dasharray="3 4"/><text x="${L - 6}" y="${(yy + 4).toFixed(1)}" text-anchor="end" font-size="11" fill="#7c8a84" font-family="monospace">${fmt(value, 2)}</text>`;
    }).join("");
    const xLabels = [0, 0.5, 1].map((fraction) => {
      const t = t0 + (t1 - t0) * fraction;
      return `<text x="${x(t).toFixed(1)}" y="${H - 8}" text-anchor="middle" font-size="11" fill="#7c8a84" font-family="monospace">${fmt(t, 0)} min</text>`;
    }).join("");
    const label = EST_CHART_LABELS[key] || key;
    const lastPoint = [...points].reverse().find((point) => point.est != null);
    const lastDot = lastPoint ? `<circle cx="${x(lastPoint.t).toFixed(1)}" cy="${y(lastPoint.est).toFixed(1)}" r="3.2" fill="#0f766e"/>` : "";
    return `<svg viewBox="0 0 ${W} ${H}" role="img" aria-label="${esc(label)} 软测量与在线读数"><rect width="${W}" height="${H}" fill="#fff"/>${grid}${xLabels}<path d="${pathFor("est")}" fill="none" stroke="#0f766e" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/><path d="${pathFor("raw")}" fill="none" stroke="#c5720b" stroke-width="1.8" stroke-dasharray="5 4" stroke-linecap="round" stroke-linejoin="round"/>${lastDot}<text x="${L}" y="16" font-size="12" fill="#56655f">— 软测量估计   --- 在线读数（仅保留未判故障的读数）</text></svg>`;
  }

  function renderEstChart() {
    const wrap = $("#est-chart");
    if (!wrap || !state.estDetail) return;
    const series = state.estDetail.result?.series || [];
    wrap.innerHTML = estChartSvg(series, state.estChartKey || "cod");
  }

  function renderEstimationDetail() {
    const root = $("#est-detail");
    const empty = $("#est-empty");
    const tag = $("#est-detail-tag");
    if (!root) return;
    const d = state.estDetail;
    if (!d) {
      root.classList.add("hidden");
      if (empty) empty.classList.remove("hidden");
      if (tag) tag.textContent = "—";
      return;
    }
    const r = d.result || {};
    const sum = d.summary || r.summary || {};
    const safety = r.safety || {};
    const health = Array.isArray(r.sensor_health) ? r.sensor_health : [];
    const faults = Array.isArray(r.faults) ? r.faults : [];
    const soft = r.soft_sensors || {};
    const val = r.hidden_state_validation || {};
    const allowed = sum.auto_execution_allowed === true;
    const faultySet = new Set(Array.isArray(sum.faulty_sensors) ? sum.faulty_sensors : []);
    const profile = safety.recommended_profile || {};
    const softCards = EST_SOFT_ORDER.map((key) => {
      const item = soft[key];
      if (!item) return "";
      const linked = EST_SENSOR_FOR_KEY[key];
      const isFaulty = Boolean(linked && faultySet.has(linked));
      const hidden = item.kind === "hidden_state";
      return `<div class="est-soft ${hidden ? "hidden-state" : ""} ${isFaulty ? "faulty" : ""}">
        <div class="k"><span>${esc(item.label || key)}</span><span class="ai-badge ${hidden ? "" : "good"}">${hidden ? "隐藏状态 · 软测量" : "软测量 · 非实测"}</span></div>
        <div class="v">${fmt(item.value, 2)}<small>${esc(item.unit || "mg/L")}</small></div>
        <div class="ci">95% CI ${fmt(item.ci95_low, 2)} – ${fmt(item.ci95_high, 2)}<br>相对标准差 ${fmt(item.relative_std_pct, 3)}%${isFaulty ? " · 对应仪表已隔离" : ""}</div>
      </div>`;
    }).join("");
    const healthRows = health.map((h) => {
      const status = h.status || "ok";
      const critical = ["stuck", "offline", "out_of_range", "drift_or_bias", "faulty"].includes(status);
      const cls = status === "ok" ? "" : critical ? "faulty" : "suspect";
      return `<div class="est-sensor ${cls}">
        <span><b>${esc(h.sensor_label || h.sensor)}</b></span>
        <span class="mono">最新 ${h.latest == null ? "—" : `${fmt(h.latest, 3)} ${esc(h.unit || "")}`}</span>
        <span>${estStatusBadge(status)}</span>
        <span class="mono e-note">${h.excluded ? "已排除，不参与滤波" : "参与滤波"}${h.innovation_z == null ? "" : ` · z ${fmt(h.innovation_z, 2)}`}${h.residual == null ? "" : ` · 残差 ${fmt(h.residual, 3)}`}</span>
      </div>`;
    }).join("");
    const faultRows = faults.length
      ? faults.map((f) => `<div class="est-fault ${f.critical ? "critical" : ""}">
          <b>${esc(f.sensor_label || f.sensor)} · ${esc(f.label || f.kind)}</b> · 检出 ${fmt(f.detected_at_min, 0)} min · ${esc(f.action === "excluded_from_estimator" ? "已隔离，不参与 EKF 更新" : "时间戳去重")}
          <div class="faint">${esc(f.evidence || "")}</div>
        </div>`).join("")
      : `<div class="est-fault" style="border-left-color:var(--teal);background:var(--teal-soft)">未检出传感器故障，6 个在线通道全部健康。</div>`;
    const injected = Array.isArray(r.injected_faults) && r.injected_faults.length
      ? `<div class="hint">注入故障：${r.injected_faults.map((f) => `${esc(f.sensor_label || f.sensor)} ${esc(f.label || f.kind)} @ ${fmt(f.start_min, 0)} min`).join("；")}</div>`
      : "";
    const validationRows = (Array.isArray(val.states) ? val.states : []).map((item) => `<div class="est-val">
      <span>${esc(item.label || item.key)}</span>
      <b>${fmt(item.estimate_final, 2)} / 真值 ${fmt(item.truth_final, 2)}</b>
      <span>平均误差 ${fmt(item.mean_abs_error_pct, 2)}% · 阈值 ${fmt(item.threshold_pct, 0)}% · CI 覆盖 ${fmt((item.ci95_coverage || 0) * 100, 0)}%</span>
    </div>`).join("");
    const diagnosticRows = (Array.isArray(safety.diagnostic_requests) ? safety.diagnostic_requests : [])
      .map((item) => `<li>${esc(item.sensor || "—")}：${esc(EST_DIAG_ACTION_LABELS[item.action] || item.action || "检查仪表")}</li>`).join("");
    const chartKey = state.estChartKey || estDefaultChartKey(sum);
    state.estChartKey = chartKey;
    const chartOptions = Object.entries(EST_CHART_LABELS).map(([key, label]) => `<option value="${key}" ${key === chartKey ? "selected" : ""}>${esc(label)}</option>`).join("");
    root.classList.remove("hidden");
    if (empty) empty.classList.add("hidden");
    if (tag) tag.textContent = `${faults.length} 故障 · ${allowed ? "可信" : "已降级"}`;
    root.innerHTML = `<div class="dataset-detail">
      <div class="ai-head">
        <div><strong>${esc(d.name)}</strong><div class="exp-id">${esc(d.id)} · ${esc(r.method || d.method || "—")} · ${esc(sum.scenario_label || sum.scenario || "—")}</div></div>
        <div class="ai-head-meta">
          <span class="ai-badge ${allowed ? "good" : "bad"}">${allowed ? "状态估计可信" : "已降级 · 禁止自动执行"}</span>
          <span class="ai-badge">仅仿真 · 不写现场</span>
          <span class="ai-badge mono">seed ${esc(r.seed ?? "—")}</span>
        </div>
      </div>
      <div class="ai-stats" style="margin-top:14px">
        <div class="ai-stat"><span>数据质量</span><b>${fmt(sum.data_quality_score, 1)}<small>/100</small></b></div>
        <div class="ai-stat"><span>估计置信度</span><b>${esc(estConfidenceLabel(sum.confidence_level))}<small>${fmt((sum.confidence || 0) * 100, 0)}%</small></b></div>
        <div class="ai-stat"><span>自动执行（仿真）</span><b>${allowed ? "允许" : "已阻止"}<small>${esc(EST_STRATEGY_LABELS[safety.strategy] || safety.strategy || "—")}</small></b></div>
        <div class="ai-stat"><span>隐藏状态最大误差</span><b>${fmt(sum.max_hidden_state_error_pct, 2)}%<small>${sum.hidden_state_within_threshold ? "阈值内" : "超阈值"}</small></b></div>
        <div class="ai-stat"><span>传感器故障</span><b>${esc(sum.fault_count ?? 0)}<small>严重 ${esc(sum.critical_fault_count ?? 0)}</small></b></div>
        <div class="ai-stat"><span>后验不确定度</span><b>${fmt(sum.uncertainty_pct, 3)}%<small>95% 区间</small></b></div>
      </div>
      <div class="${allowed ? "est-fault" : "cal-banner"}" style="margin-top:14px;${allowed ? "border-left-color:var(--teal);background:var(--teal-soft)" : ""}">
        <b>${allowed ? "安全策略：" : "降级策略："}</b>${esc(safety.reason || "—")}
        ${safety.hold_current_controls ? `<div style="margin-top:6px"><b>动作：</b>保持当前控制，禁止基于坏数据自动执行；推荐安全基线 DO ${fmt(profile.do_setpoint_mg_l, 1)} mg/L、内回流 ${fmt(profile.internal_recirc_ratio, 1)}、RAS ${fmt(profile.ras_ratio, 1)}（仅仿真参考）。</div>` : ""}
        ${diagnosticRows ? `<div style="margin-top:6px"><b>诊断请求：</b><ul style="margin:4px 0 0 18px;padding:0">${diagnosticRows}</ul></div>` : ""}
        <div style="margin-top:6px">标定实验请求：<b>${esc(safety.calibration_experiment_request?.status || "—")}</b>（修复仪表并取得有效数据后，再走候选标定；不会自动改生产参数）</div>
      </div>
      <div class="block-title">软测量与隐藏状态（估计值 ± 95% 置信区间）</div>
      <div class="est-soft-grid">${softCards}</div>
      <div class="block-title">软测量 vs 在线读数</div>
      <div class="field" style="max-width:240px"><label for="est-chart-key">查看变量</label><select id="est-chart-key" class="control">${chartOptions}</select></div>
      <div id="est-chart" class="est-chart-wrap" style="margin-top:10px"></div>
      <div class="block-title">传感器健康与故障定位</div>
      ${injected}
      <div class="est-sensors" style="margin-top:8px">${healthRows}</div>
      <div class="est-fault-list" style="margin-top:10px">${faultRows}</div>
      <div class="block-title">隐藏状态仿真验收</div>
      <p class="hint" style="margin-top:0">${esc(val.note || "仿真真值仅用于验收，不是现场实测")}；从 ${fmt(val.evaluation_from_min, 0)} min 起统计 ${esc(val.evaluated_samples ?? 0)} 个样本。</p>
      <div class="est-validation">${validationRows}</div>
      <details><summary class="hint" style="margin:12px 0 0;cursor:pointer">查看完整 JSON（逐样本序列、软测量、安全策略）</summary><pre style="white-space:pre-wrap;word-break:break-word;font-size:12px;background:var(--paper-2);border:1px solid var(--line);border-radius:10px;padding:10px;max-height:280px;overflow:auto">${esc(JSON.stringify(r, null, 2))}</pre></details>
    </div>`;
    renderEstChart();
  }

  async function loadEstimationDetail(id) {
    const seq = ++state.estSeq;
    if (!id) { state.estDetail = null; renderEstimationDetail(); return; }
    try {
      const detail = await api(`/api/v1/estimation/runs/${encodeURIComponent(id)}`);
      if (seq !== state.estSeq || state.estRunId !== id) return;
      state.estDetail = detail;
      renderEstimationDetail();
    } catch (error) {
      toast(`加载状态估计详情失败：${error.message}`, "error");
    }
  }

  async function loadEstimationRuns(options = {}) {
    try {
      const data = await api("/api/v1/estimation/runs?limit=20");
      const items = Array.isArray(data.items) ? data.items : [];
      state.estRuns = items;
      if (state.estRunId && !items.some((item) => item.id === state.estRunId)) state.estRunId = null;
      if (!state.estRunId && items.length) state.estRunId = items[0].id;
      renderEstimationRuns();
      if (state.estRunId) {
        if (!state.estDetail || state.estDetail.id !== state.estRunId) await loadEstimationDetail(state.estRunId);
      } else {
        state.estDetail = null;
        renderEstimationDetail();
      }
    } catch (error) {
      if (!options.quiet) toast(`加载状态估计失败：${error.message}`, "error");
      const el = $("#est-list");
      if (el) el.innerHTML = `<div class="empty">读取失败<small>${esc(error.message)}</small></div>`;
    }
  }

  async function selectEstRun(id) {
    if (!id) return;
    state.estRunId = id;
    state.estDetail = null;
    state.estChartKey = null;
    renderEstimationRuns();
    await loadEstimationDetail(id);
  }

  async function runEstimation() {
    if (state.estBusy) return;
    const name = ($("#est-name")?.value || "").trim() || "EKF 状态估计";
    const scenario = $("#est-scenario")?.value || "clean";
    const minDur = estScenarioMinDuration(scenario);
    const durationRaw = num($("#est-duration")?.value, NaN);
    const duration = Math.round(durationRaw);
    const durationHint = $("#est-duration-hint");
    if (!Number.isFinite(durationRaw) || duration < minDur || duration > 4320) {
      if (durationHint) { durationHint.textContent = `当前工况仿真时长需为 ${minDur}–4320 分钟`; durationHint.classList.add("is-warn"); }
      toast(`当前工况仿真时长需为 ${minDur}–4320 分钟（故障窗口不会超出仿真时长）。`, "warn");
      $("#est-duration")?.focus();
      return;
    }
    const sampleRaw = num($("#est-sample")?.value, NaN);
    const sample = Math.round(sampleRaw);
    if (!Number.isFinite(sampleRaw) || sample < 5 || sample > 120) {
      toast("采样间隔需为 5–120 分钟。", "warn");
      $("#est-sample")?.focus();
      return;
    }
    if (durationHint) { durationHint.classList.remove("is-warn"); durationHint.textContent = minDur > 300 ? `该工况最短 ${minDur} 分钟（故障窗口需完整落在仿真时长内）` : "当前工况最短 300 分钟"; }
    state.estBusy = true;
    applyRoleGates();
    try {
      const created = await api("/api/v1/estimation/runs", {
        method: "POST",
        body: JSON.stringify({name, scenario, duration_min: duration, sample_every_min: sample}),
      });
      state.estRunId = created.id;
      state.estDetail = created;
      state.estChartKey = null;
      renderEstimationDetail();
      const s = created.summary || {};
      toast(s.auto_execution_allowed ? `状态估计完成：数据质量 ${fmt(s.data_quality_score, 1)}，可信` : `状态估计完成：${s.fault_count ?? 0} 个故障，已降级并禁止自动执行`, s.auto_execution_allowed ? "info" : "warn");
      await loadEstimationRuns();
    } catch (error) {
      toast(`运行状态估计失败：${error.message}`, "error");
    } finally {
      state.estBusy = false;
      applyRoleGates();
    }
  }

  function renderEstLoopResult(detail) {
    const out = $("#est-loop-result");
    if (!out || !detail) return;
    const s = detail.summary || {};
    const ok = detail.status === "succeeded";
    const executed = Number(s.executed_actions) || 0;
    const blocks = Number(s.estimation_blocks) || 0;
    const held = JSON.stringify(s.final_controls ?? null) === JSON.stringify(s.initial_controls ?? null);
    const faulty = Array.isArray(s.estimation_guard?.faulty_sensors) ? s.estimation_guard.faulty_sensors.join("、") : "—";
    const pass = ok && executed === 0 && blocks > 0 && held;
    out.innerHTML = `<div class="est-fault ${pass ? "" : "critical"}" style="${pass ? "border-left-color:var(--teal);background:var(--teal-soft)" : ""}">
      <b>${pass ? "验收通过：坏数据下没有自动执行任何动作" : `当前状态：${esc(detail.status || "—")}（请查看回放）`}</b>
      <div class="ai-stats" style="margin-top:10px">
        <div class="ai-stat"><span>周期</span><b>${esc(detail.cycles_completed ?? 0)}<small>/${esc(detail.cycles_requested ?? 0)}</small></b></div>
        <div class="ai-stat"><span>已执行动作</span><b>${executed}<small>仿真内</small></b></div>
        <div class="ai-stat"><span>估计保护</span><b>${blocks}<small>周期被阻止</small></b></div>
        <div class="ai-stat"><span>控制变更</span><b>${esc(s.control_changes ?? 0)}<small>${held ? "保持当前控制" : "已变化"}</small></b></div>
        <div class="ai-stat"><span>越界执行</span><b>${s.zero_violation_execution === false ? "—" : "0"}<small>通过</small></b></div>
        <div class="ai-stat"><span>故障通道</span><b>${esc(faulty)}<small>由 EKF 隔离</small></b></div>
      </div>
      <div class="btn-row" style="margin-top:12px"><button class="btn" type="button" data-open-ai-cycle="${esc(detail.id)}">在 AI 闭环页签查看逐步回放</button></div>
    </div>`;
  }

  async function runEstimationLoop() {
    if (state.estLoopBusy) return;
    state.estLoopBusy = true;
    applyRoleGates();
    const status = $("#est-loop-status");
    const out = $("#est-loop-result");
    if (status) status.textContent = "启动中…";
    if (out) out.innerHTML = "";
    try {
      const body = {
        name: "坏数据闭环验收 · 3 周期",
        model: "asm2d",
        mode: "auto",
        cycles: 3,
        cycle_min: 60,
        warmup_min: 720,
        disturbance_amplitude: 0.08,
        sensor_faults: aiFaultSpecs("compound"),
      };
      const created = await api("/api/v1/ai/cycles", {method: "POST", body: JSON.stringify(body)});
      state.estLoopCycleId = created.id;
      let detail = created;
      for (let attempt = 0; attempt < 240; attempt += 1) {
        if (attempt > 0 || detail.status === "running") {
          detail = await api(`/api/v1/ai/cycles/${encodeURIComponent(created.id)}`);
        }
        if (detail.status !== "running") break;
        if (status) status.textContent = `运行中 ${detail.cycles_completed || 0}/${detail.cycles_requested || 3} 周期…`;
        await new Promise((resolve) => setTimeout(resolve, 1500));
      }
      state.estLoopDetail = detail;
      if (status) status.textContent = detail.status === "succeeded" ? "验收完成" : detail.status === "failed" ? "运行失败" : "仍在运行，请稍后到 AI 闭环查看";
      renderEstLoopResult(detail);
      loadAiCycles({quiet: true});
    } catch (error) {
      if (status) status.textContent = "启动失败";
      toast(`坏数据闭环验收失败：${error.message}`, "error");
    } finally {
      state.estLoopBusy = false;
      applyRoleGates();
    }
  }

  async function loadEstimationTab(options = {}) {
    await loadEstimationRuns(options);
  }

  /* ---------- benchmarks & calibration ---------- */
  const DQ_METRIC_LABELS = {flow: "流量", cod: "COD", bod: "BOD5", ss: "SS", nh4_n: "NH4-N", tn: "TN", tp: "TP", po4_p: "PO4-P", do: "DO", temperature: "水温", ph: "pH", mlss: "MLSS"};
  const IDENT_LABELS = {identifiable: "可辨识", weak: "较弱", unidentifiable: "不可辨识", at_bound: "贴边"};
  const BENCH_STATUS_LABELS = {pass: "通过", partial: "部分对齐", fail: "未通过"};
  const ISSUE_LABELS = {schema: "结构错误", invalid_time: "时间无效", non_numeric: "非数值", non_finite: "非有限值", out_of_range: "越界", duplicate_time: "重复时间", gap: "采样缺口", spike: "单步跳变", stuck_value: "连续卡值", no_update: "连续缺测", empty_row: "空行"};

  function qcLabel(kind) { return ISSUE_LABELS[kind] || kind || "未知"; }
  function identLabel(value) { return IDENT_LABELS[value] || value || "—"; }

  function renderBenchmarks() {
    const root = $("#bench-list");
    const tag = $("#bench-tag");
    const payload = state.benchmarks;
    if (!payload || !Array.isArray(payload.benchmarks)) {
      root.innerHTML = `<div class="hint">基准报告加载中或暂不可用。</div>`;
      return;
    }
    if (tag) tag.textContent = `CI 锁定 · v${payload.version || "—"}`;
    const benchMeta = $("#bench-sub-meta-bench");
    if (benchMeta) {
      const okCount = payload.benchmarks.filter((item) => item.status === "pass").length;
      benchMeta.textContent = `${okCount}/${payload.benchmarks.length} 通过`;
    }
    root.innerHTML = payload.benchmarks.map((report) => {
      const status = report.status || "partial";
      const alignLabel = report.reference_aligned === true ? "Table 6 已对齐" : report.reference_aligned === false ? "存在未通过项" : "无官方参考输出（仅锁定基线）";
      const alignClass = report.reference_aligned === true ? "good" : report.reference_aligned === false ? "bad" : "warn";
      const open = state.benchOpen === report.id ? " open" : "";
      const rows = (report.items || []).map((it) => {
        const pass = it.passed === null || it.passed === undefined
          ? `<span class="bench-pill info">记录</span>`
          : it.passed
            ? `<span class="bench-pill ok">通过</span>`
            : `<span class="bench-pill bad">未过</span>`;
        return `<div class="bench-row">
          <span class="mono" title="${esc(it.note || "")}">${esc(it.metric)}<small class="faint"> ${esc(it.unit || "")}</small></span>
          <span class="b-actual mono">实测 ${fmt(it.actual, 3)}</span>
          <span class="b-ref mono">参考 ${it.reference === null || it.reference === undefined ? "—" : fmt(it.reference, 3)}</span>
          <span class="b-err mono">误差 ${it.relative_error_pct === null || it.relative_error_pct === undefined ? "—" : `${fmt(it.relative_error_pct, 1)}%`}</span>
          ${pass}
        </div>`;
      }).join("");
      const missing = (report.missing_modules || []).length
        ? `<div class="bench-missing"><b>缺失模块（不伪造）：</b>${report.missing_modules.map(esc).join("、")}</div>`
        : "";
      const notes = (report.notes || []).map((note) => `<div class="bench-note">· ${esc(note)}</div>`).join("");
      const pillStatus = status === "pass" ? "succeeded" : status === "fail" ? "failed" : "partial";
      return `<details class="bench-card" data-bench-id="${esc(report.id)}"${open}>
        <summary>
          <span>${esc(report.title || report.id)}</span>
          <span class="status-pill ${statusClass(pillStatus)}" data-status="${esc(pillStatus)}"><span class="dot"></span><span>${esc(BENCH_STATUS_LABELS[status] || status)}</span></span>
          <span class="ai-badge ${alignClass}">${esc(alignLabel)}</span>
          <span class="ai-badge">${report.official_parameter_set ? "官方参数集" : "站点候选参数"}</span>
          ${report.scope_complete === false ? `<span class="ai-badge warn">范围不完整</span>` : ""}
        </summary>
        <div class="bench-card-body">
          <div class="bench-note"><b>范围：</b>${esc(report.scope || "—")}</div>
          <div class="bench-note"><b>参考：</b>${esc(report.reference || "—")}</div>
          <div class="bench-note"><b>官方全厂对齐：</b>${report.official_parity ? "是" : "否（如实标 partial）"}</div>
          ${missing}
          ${notes}
          <div class="bench-items">
            <div class="bench-row head"><span>指标</span><span>实测</span><span>参考</span><span>相对误差</span><span>判定</span></div>
            ${rows}
          </div>
        </div>
      </details>`;
    }).join("");
  }

  async function loadBenchmarks(options = {}) {
    if (state.benchmarks && options.quiet) { renderBenchmarks(); return; }
    try {
      state.benchmarks = await api("/api/v1/benchmarks");
      renderBenchmarks();
    } catch (error) {
      if (!options.quiet) toast(`加载基准报告失败：${error.message}`, "error");
      const root = $("#bench-list");
      if (root) root.innerHTML = `<div class="hint">基准报告加载失败：${esc(error.message)}</div>`;
    }
  }

  function datasetUnusableReason(dataset) {
    const qc = dataset?.qc || {};
    if (qc.usable === true) return "";
    const reasons = [];
    const validRows = Number(qc.rows_valid ?? dataset?.row_count ?? 0);
    if (validRows < 8) reasons.push(`有效行数不足（${validRows}/8 行）`);
    const score = Number(qc.score);
    if (Number.isFinite(score) && score < 50) reasons.push(`质量分低于 50（${fmt(score, 1)} 分）`);
    return reasons.length ? reasons.join("；") : "质量检查未通过";
  }

  function renderCalDatasetNote() {
    const select = $("#cal-dataset");
    const note = $("#cal-dataset-note");
    if (!select || !note) return;
    const dataset = (state.datasets || []).find((item) => item.id === select.value);
    const reason = dataset ? datasetUnusableReason(dataset) : "";
    note.textContent = reason ? `暂不可用于标定：${reason}；请补足并重新导入。` : "";
    note.classList.toggle("is-warn", Boolean(reason));
  }

  function renderDatasetList() {
    const list = $("#ds-list");
    const items = state.datasets || [];
    if (!items.length) {
      list.innerHTML = `<div class="hint" style="margin:0">还没有数据集。可以点上方“填入合成样例”体验体检流程，或粘贴真实 CSV。</div>`;
    } else {
      list.innerHTML = items.map((item) => {
        const qc = item.qc || {};
        const usable = qc.usable === true;
        const reason = datasetUnusableReason(item);
        const validRows = Number(qc.rows_valid ?? item.row_count ?? 0);
        return `<button class="queue-item ${item.id === state.datasetId ? "active" : ""}" type="button" data-dataset="${esc(item.id)}" title="${usable ? "" : esc(reason)}">
          <span class="q-name" title="${esc(item.name)}">${esc(item.name)}</span>
          <span class="ai-badge ${usable ? "good" : "warn"}">${usable ? "可用" : "暂不可用"} · ${fmt(qc.score, 0)} 分</span>
          <span class="q-time">${usable ? `${(item.row_count || 0)} 行` : `有效 ${validRows}/8 行`}</span>
        </button>`;
      }).join("");
    }
    const select = $("#cal-dataset");
    if (select) {
      const previous = state.datasetId || select.value;
      select.innerHTML = items.length
        ? items.map((item) => {
          const usable = item.qc?.usable === true;
          return `<option value="${esc(item.id)}">${esc(item.name)}（${item.row_count} 行${usable ? "" : " · 暂不可用于标定"}）</option>`;
        }).join("")
        : `<option value="">先导入数据集</option>`;
      if (previous && items.some((item) => item.id === previous)) select.value = previous;
    }
    renderCalDatasetNote();
  }

  function renderDatasetDetail() {
    const root = $("#ds-detail");
    const detail = state.datasetDetail;
    if (!detail) { root.innerHTML = ""; return; }
    const qc = detail.qc || {};
    const schema = detail.schema || {};
    const issues = Array.isArray(qc.issues) ? qc.issues : [];
    const issueChips = issues.length
      ? issues.map((issue) => `<span class="issue-chip ${esc(issue.severity || "")}">${esc(qcLabel(issue.kind))} × ${esc(issue.count)}</span>`).join("")
      : `<span class="issue-chip">未发现质量问题</span>`;
    const metricRows = Object.entries(qc.metrics || {}).map(([metric, stat]) => `
      <div class="bench-row">
        <span class="mono">${esc(DQ_METRIC_LABELS[metric] || metric)}</span>
        <span class="mono">均值 ${fmt(stat.mean, 2)} ${esc(stat.unit || "")}</span>
        <span class="mono">范围 ${fmt(stat.min, 2)}–${fmt(stat.max, 2)}</span>
        <span class="mono">缺失 ${esc(stat.missing ?? 0)}</span>
        <span class="bench-pill info">${esc(stat.count ?? 0)} 有效</span>
      </div>`).join("");
    const cols = (schema.columns || []).map((col) => `<span class="issue-chip">${esc(col.source)} → ${esc(col.canonical)} · ${esc(col.unit)}${col.factor_to_canonical !== 1 ? ` ×${col.factor_to_canonical}` : ""}</span>`).join("");
    const preview = Array.isArray(detail.normalized_csv_preview) ? detail.normalized_csv_preview.join("\n") : "";
    root.innerHTML = `<div class="dataset-detail">
      <div class="ai-head">
        <div><strong>${esc(detail.name)}</strong><div class="exp-id">${esc(detail.id)} · ${esc(detail.row_count)} 行 · 解析器 ${esc(qc.parser_version || "—")}</div></div>
        <div class="ai-head-meta">
          <span class="ai-badge ${qc.usable === true ? "good" : "warn"}">${qc.usable === true ? "可用于标定" : "暂不可用"}</span>
          <span class="ai-badge">质量分 ${fmt(qc.score, 1)} / 100</span>
          <span class="ai-badge">${esc(qc.rows_total ?? 0)} 行原始</span>
          <span class="ai-badge">${esc(qc.rows_skipped ?? 0)} 行跳过</span>
          <span class="ai-badge">${esc(qc.duplicate_timestamps ?? 0)} 个重复时间</span>
        </div>
      </div>
      <div class="issue-chips">${issueChips}</div>
      ${qc.usable === true ? "" : `<p class="bench-missing"><b>暂不可用于标定：</b>${esc(datasetUnusableReason(detail))}。标定至少需要 8 行有效数据且质量分不低于 50；请补足观测后重新导入。</p>`}
      <div class="bench-items">${metricRows}</div>
      ${cols ? `<div><div class="block-title" style="margin:4px 0 6px">列映射与单位统一</div><div class="issue-chips">${cols}</div></div>` : ""}
      ${preview ? `<details><summary class="hint" style="margin:0;cursor:pointer">查看规范化 CSV 前 5 行</summary><pre>${esc(preview)}</pre></details>` : ""}
    </div>`;
  }

  async function loadDatasetDetail(id) {
    if (!id) { state.datasetDetail = null; renderDatasetDetail(); return; }
    try {
      const detail = await api(`/api/v1/datasets/${encodeURIComponent(id)}`);
      if (state.datasetId !== id) return;
      state.datasetDetail = detail;
      renderDatasetDetail();
    } catch (error) {
      toast(`加载数据集详情失败：${error.message}`, "error");
    }
  }

  async function loadDatasets(options = {}) {
    try {
      const payload = await api("/api/v1/datasets?limit=50");
      state.datasets = Array.isArray(payload.items) ? payload.items : [];
      const dataMeta = $("#bench-sub-meta-data");
      if (dataMeta) dataMeta.textContent = `${state.datasets.length} 个数据集`;
      if (state.datasetId && !state.datasets.some((item) => item.id === state.datasetId)) state.datasetId = null;
      if (!state.datasetId && state.datasets.length) state.datasetId = state.datasets[0].id;
      renderDatasetList();
      if (state.datasetId) await loadDatasetDetail(state.datasetId);
      else { state.datasetDetail = null; renderDatasetDetail(); }
    } catch (error) {
      if (!options.quiet) toast(`加载数据集失败：${error.message}`, "error");
    }
  }

  async function selectDataset(id) {
    state.datasetId = id;
    renderDatasetList();
    await loadDatasetDetail(id);
  }

  async function fillSampleDataset() {
    const button = $("#ds-sample");
    if (button) button.disabled = true;
    try {
      const sample = await api("/api/v1/datasets/sample");
      $("#ds-name").value = sample.name || "示例数据（合成）";
      $("#ds-csv").value = sample.csv || "";
      toast(sample.note || "已填入合成样例");
    } catch (error) {
      toast(`读取样例失败：${error.message}`, "error");
    } finally {
      if (button) button.disabled = false;
    }
  }

  async function fillPublicDataset() {
    const button = $("#ds-public");
    if (button) button.disabled = true;
    try {
      const item = await api("/api/v1/datasets/public");
      $("#ds-name").value = item.name || "UCI 城市污水处理厂真实公开数据（30 天）";
      $("#ds-csv").value = item.csv || "";
      toast("已填入 UCI 真实公开数据（30 天，CC BY 4.0）");
    } catch (error) {
      toast(`读取公开数据失败：${error.message}`, "error");
    } finally {
      if (button) button.disabled = false;
    }
  }

  async function importDataset() {
    if (state.datasetsBusy) return;
    const name = ($("#ds-name").value || "").trim();
    const csv = $("#ds-csv").value || "";
    if (!name) { toast("请先填写数据集名称", "warn"); return; }
    if (!csv.trim()) { toast("请粘贴 CSV 内容或先填入样例", "warn"); return; }
    state.datasetsBusy = true;
    applyRoleGates();
    try {
      const created = await api("/api/v1/datasets", {method: "POST", body: JSON.stringify({name, csv})});
      state.datasetId = created.id;
      state.datasetDetail = created;
      toast(`已导入 ${created.row_count} 行，质量分 ${fmt(created.qc?.score, 1)}`);
      await loadDatasets({quiet: true});
    } catch (error) {
      toast(`导入失败：${error.message}`, "error");
    } finally {
      state.datasetsBusy = false;
      applyRoleGates();
    }
  }

  function calRecommendationZh(text) {
    const raw = String(text || "").trim();
    if (!raw) return "";
    const partial = raw.match(/^(\d+)\/(\d+) selected parameters identifiable; review weak\/at-bound parameters and add informative observations; candidate is not auto-applied$/);
    if (partial) return `${partial[1]}/${partial[2]} 个所选参数可辨识；其余参数偏弱或贴边。请复核这些参数并补充更有信息量的观测，候选参数不会自动应用。`;
    if (raw === "candidate fit converged with all selected parameters identifiable; requires manual approval and regression gate before any production parameter change") {
      return "候选参数拟合已收敛，且所选参数均可辨识；仍需人工审批与回归门通过后，才能变更生产参数。";
    }
    if (raw === "candidate passed residual fit but has strongly correlated parameters; review correlation pairs and add excitation/observations before approval") {
      return "候选参数残差拟合通过，但存在强相关参数；请先复核相关参数对，并补充激励/观测后再审批。";
    }
    return raw;
  }

  function renderCalList() {
    const list = $("#cal-list");
    const jobs = state.calJobs || [];
    const calMeta = $("#bench-sub-meta-calib");
    if (calMeta) calMeta.textContent = jobs.length ? `${jobs.length} 个任务` : "暂无任务";
    if (!jobs.length) {
      list.innerHTML = `<div class="hint" style="margin:0">还没有标定任务。选好数据集后，让 AI 检查偏差自动触发，或直接排队标定。</div>`;
      return;
    }
    list.innerHTML = jobs.map((job) => `<button class="queue-item ${job.id === state.calJobId ? "active" : ""}" type="button" data-cal-job="${esc(job.id)}">
      <span class="q-name" title="${esc(job.name)}">${esc(job.name)}</span>
      <span class="status-pill ${statusClass(job.status)}" data-status="${esc(job.status)}"><span class="dot"></span><span>${esc(statusLabel(job.status))}</span></span>
      <span class="q-time">${esc(job.dataset_id || "")}</span>
    </button>`).join("");
  }

  function renderCalDetail() {
    const root = $("#cal-detail");
    const job = state.calDetail;
    if (!job) { root.innerHTML = ""; return; }
    const result = job.result && typeof job.result === "object" ? job.result : null;
    const params = result && Array.isArray(result.parameters) ? result.parameters : [];
    const paramRows = params.map((p) => {
      const ident = p.identifiability || "weak";
      const cls = ident === "identifiable" ? "good" : ident === "unidentifiable" || ident === "at_bound" ? "bad" : "warn";
      return `<div class="cal-param">
        <span class="mono">${esc(p.key)}<small>${esc(p.unit || "")}</small></span>
        <span class="mono">${fmt(p.initial, 4)} → <b>${fmt(p.calibrated, 4)}</b><small>Δ ${fmt(p.delta, 4)}</small></span>
        <span class="mono">±${fmt(p.posterior_std, 4)}<small>相对 ${fmt((p.relative_std || 0) * 100, 1)}%</small></span>
        <span class="ai-badge ${cls}">${esc(identLabel(ident))}</span>
      </div>`;
    }).join("");
    const unc = result?.uncertainty;
    const ciRows = Array.isArray(unc?.laplace_ci95) ? unc.laplace_ci95.map((c) => `<div class="bench-row">
      <span class="mono">${esc(c.key)}</span>
      <span class="mono">${fmt(c.estimate, 4)}</span>
      <span class="mono">95% CI ${fmt(c.lower, 4)} – ${fmt(c.upper, 4)}</span>
      <span class="bench-pill info">±${fmt(c.std, 4)}</span>
    </div>`).join("") : "";
    const profiles = unc?.profile_likelihood && typeof unc.profile_likelihood === "object" ? Object.entries(unc.profile_likelihood) : [];
    const profileRows = profiles.map(([key, pr]) => {
      const bounded = pr.identifiable ? "可辨识" : "边界受限/弱可辨识";
      const lo = pr.lower == null ? "边界" : fmt(pr.lower, 4);
      const hi = pr.upper == null ? "边界" : fmt(pr.upper, 4);
      return `<div class="bench-row">
        <span class="mono">${esc(key)}</span>
        <span class="mono">profile 95% CI ${lo} – ${hi}</span>
        <span class="bench-pill ${pr.identifiable ? "pass" : "partial"}">${bounded}</span>
        <span class="mono">${esc((pr.points || []).length)} 点</span>
      </div>`;
    }).join("");
    const mcmc = unc?.mcmc_laplace;
    const mcmcBlock = mcmc ? `<div class="ai-goal"><b>Laplace MCMC 诊断：</b>接受率 ${fmt((mcmc.acceptance_rate || 0) * 100, 1)}% · 最大 R-hat ${fmt(Math.max(...(mcmc.rhat || [1])), 3)} · 最小 ESS ${fmt(Math.min(...(mcmc.ess || [0])), 0)}（${esc(mcmc.chains || 0)} 链 × ${esc(mcmc.steps || 0)} 步）</div>` : "";
    const uncertaintyBlock = unc ? `<details ${profiles.length ? "open" : ""}><summary class="hint" style="margin:0;cursor:pointer">参数不确定性（Laplace CI${profiles.length ? " / profile 置信区间 / MCMC" : ""}）</summary>
      <div class="bench-items">${ciRows}${profileRows}</div>${mcmcBlock}
    </details>` : "";
    const objective = result?.objective || {};
    const fim = result?.fim || {};
    const residualSummary = result?.residual_summary || {};
    const strongPairs = result?.strong_correlation_pairs || [];
    const pairsText = strongPairs.length
      ? strongPairs.map((pair) => `${pair.a} ↔ ${pair.b}（${fmt(pair.correlation, 3)}）`).join("；")
      : "未发现 |r|≥0.95 的参数对";
    const residuals = result && Array.isArray(result.residuals) ? result.residuals : [];
    const residualRows = residuals.slice(0, 8).map((r) => `<div class="bench-row">
      <span class="mono">${esc(r.metric)} @ ${fmt(r.minute, 0)} min</span>
      <span class="mono">实测 ${fmt(r.observed, 3)}</span>
      <span class="mono">预测 ${fmt(r.predicted, 3)}</span>
      <span class="mono">残差 ${fmt(r.residual, 3)}</span>
      <span class="bench-pill info">归一 ${fmt(r.normalized_residual, 3)}</span>
    </div>`).join("");
    const activeJob = ["queued", "running"].includes(job.status);
    const resultBlock = result ? `<div class="cal-result">
      <div class="ai-stats">
        <div class="ai-stat"><span>目标函数</span><b>${fmt(objective.initial, 4)} → ${fmt(objective.final, 4)}<small>下降 ${fmt(objective.reduction_pct, 1)}%</small></b></div>
        <div class="ai-stat"><span>残差点数</span><b>${esc(residualSummary.count ?? objective.residual_count ?? 0)}<small>归一 RMSE ${fmt(residualSummary.rmse_normalized, 3)}</small></b></div>
        <div class="ai-stat"><span>FIM 秩 / 条件数</span><b>${esc(fim.rank ?? "—")} / ${esc(fim.parameter_count ?? "—")}<small>cond ${fmt(fim.condition_number, 1)}</small></b></div>
        <div class="ai-stat"><span>可辨识参数</span><b>${params.filter((p) => p.identifiability === "identifiable").length} / ${params.length}<small>相对标准差 ≤ 25%</small></b></div>
      </div>
      <div class="bench-items">${paramRows}</div>
      ${uncertaintyBlock}
      <div class="ai-goal"><b>强相关参数对（|r|≥0.95）：</b>${esc(pairsText)}</div>
      <div class="ai-goal"><b>AI 建议：</b>${esc(calRecommendationZh(result.recommendation) || "—")}</div>
      <div class="ai-badge warn">auto_applied=${esc(result.auto_applied)} · requires_approval=${esc(result.requires_approval)} · production_parameters_changed=${esc(result.production_parameters_changed)}</div>
      ${residualRows ? `<details><summary class="hint" style="margin:0;cursor:pointer">查看前 ${Math.min(8, residuals.length)} 条归一残差</summary><div class="bench-items">${residualRows}</div></details>` : ""}
      <details><summary class="hint" style="margin:0;cursor:pointer">查看完整 JSON（FIM、相关矩阵、后验）</summary><pre style="white-space:pre-wrap;word-break:break-word;font-size:12px;background:var(--paper-2);border:1px solid var(--line);border-radius:10px;padding:10px;max-height:280px;overflow:auto">${esc(JSON.stringify(result, null, 2))}</pre></details>
    </div>` : `<div class="hint">标定任务${job.status === "queued" ? "排队中" : job.status === "running" ? "运行中，正在计算雅可比与参数后验…" : "暂无结果"}。</div>`;
    root.innerHTML = `<div class="ai-head">
      <div><strong>${esc(job.name)}</strong><div class="exp-id">${esc(job.id)} · 数据集 ${esc(job.dataset_id)}</div></div>
      <div class="ai-head-meta">
        <span class="status-pill ${statusClass(job.status)}" data-status="${esc(job.status)}"><span class="dot"></span><span>${esc(statusLabel(job.status))}</span></span>
        <span class="ai-badge warn">仅仿真候选</span>
        <span class="ai-badge">不会自动应用</span>
        <span class="ai-badge">需人工审批</span>
        ${activeJob ? `<button class="btn danger" type="button" data-cal-cancel="${esc(job.id)}">取消标定</button>` : ""}
      </div>
    </div>
    ${job.error ? `<div class="ai-goal">失败原因：${esc(job.error)}</div>` : ""}
    ${resultBlock}`;
    applyRoleGates();
  }

  async function loadCalDetail(id) {
    const seq = ++state.calSeq;
    if (!id) { state.calDetail = null; renderCalDetail(); return; }
    try {
      const detail = await api(`/api/v1/calibrations/${encodeURIComponent(id)}`);
      if (seq !== state.calSeq || state.calJobId !== id) return;
      state.calDetail = detail;
      renderCalDetail();
    } catch (error) {
      toast(`加载标定详情失败：${error.message}`, "error");
    }
  }

  function scheduleCalPoll() {
    if (state.calPollTimer) { clearTimeout(state.calPollTimer); state.calPollTimer = null; }
    const job = state.calDetail;
    if (state.tab !== "bench" || !job || !["queued", "running"].includes(job.status)) return;
    const id = job.id;
    state.calPollTimer = setTimeout(async () => {
      state.calPollTimer = null;
      if (state.tab !== "bench") return;
      await loadCalJobs({quiet: true, keepDetail: true});
      if (state.calJobId === id) scheduleCalPoll();
    }, 1800);
  }

  async function loadCalJobs(options = {}) {
    try {
      const payload = await api("/api/v1/calibrations?limit=50");
      state.calJobs = Array.isArray(payload.items) ? payload.items : [];
      if (state.calJobId && !state.calJobs.some((job) => job.id === state.calJobId)) state.calJobId = null;
      if (!state.calJobId && state.calJobs.length) state.calJobId = state.calJobs[0].id;
      renderCalList();
      if (state.calJobId) await loadCalDetail(state.calJobId);
      else { state.calDetail = null; renderCalDetail(); }
      scheduleCalPoll();
    } catch (error) {
      if (!options.quiet) toast(`加载标定任务失败：${error.message}`, "error");
    }
  }

  async function selectCalJob(id) {
    state.calJobId = id;
    renderCalList();
    await loadCalDetail(id);
    scheduleCalPoll();
  }

  async function submitCalibration(auto) {
    if (state.calBusy) return;
    const datasetId = $("#cal-dataset")?.value || state.datasetId || "";
    if (!datasetId) { toast("请先导入并选择一个可用数据集", "warn"); return; }
    const dataset = (state.datasets || []).find((item) => item.id === datasetId);
    const unusableReason = dataset ? datasetUnusableReason(dataset) : "";
    if (unusableReason) { toast(`该数据集暂不可用于标定：${unusableReason}`, "warn"); return; }
    const name = ($("#cal-name")?.value || "").trim();
    state.calBusy = true;
    applyRoleGates();
    try {
      let job;
      if (auto) {
        const threshold = Math.max(0, Math.min(1000, num($("#cal-threshold").value, 15)));
        const body = {dataset_id: datasetId, threshold_pct: threshold, uncertainty: Boolean($("#cal-uncertainty")?.checked)};
        if (name) body.name = name;
        const response = await api("/api/v1/calibrations/auto", {method: "POST", body: JSON.stringify(body)});
        if (!response.triggered) {
          toast(`偏差 ${fmt(response.drift_pct, 2)}% 未超过阈值 ${fmt(response.threshold_pct, 1)}%，未触发标定`);
          return;
        }
        job = response.job;
        toast(`偏差 ${fmt(response.drift_pct, 2)}% 超过阈值，已自动排队标定（仅仿真候选）`);
      } else {
        const body = {
          name: name || `手动标定 · ${new Date().toLocaleString("zh-CN", {hour12: false})}`,
          dataset_id: datasetId,
          model: "bsm1",
          parameters: [],
          uncertainty: Boolean($("#cal-uncertainty")?.checked),
        };
        job = await api("/api/v1/calibrations", {method: "POST", body: JSON.stringify(body)});
        toast("标定任务已排队（仅仿真候选，不会自动替换生产参数）");
      }
      if ($("#cal-name")) $("#cal-name").value = "";
      state.calJobId = job.id;
      await loadCalJobs({quiet: true});
      await selectCalJob(job.id);
      scheduleCalPoll();
    } catch (error) {
      toast(`提交标定失败：${error.message}`, "error");
    } finally {
      state.calBusy = false;
      applyRoleGates();
    }
  }

  async function cancelCalJob(id) {
    try {
      await api(`/api/v1/calibrations/${encodeURIComponent(id)}/cancel`, {method: "POST", body: "{}"});
      toast("已请求取消标定");
      await loadCalJobs({quiet: true});
    } catch (error) {
      toast(`取消标定失败：${error.message}`, "error");
    }
  }

  async function loadBenchTab(options = {}) {
    await Promise.all([loadBenchmarks(options), loadDatasets(options), loadCalJobs(options)]);
  }

  const MPC_PRESETS = {
    balanced: {effluent_weight: 1.0, energy_weight: 0.15, chemical_weight: 0.10, sludge_weight: 0.05, move_weight: 0.20},
    quality: {effluent_weight: 2.0, energy_weight: 0.05, chemical_weight: 0.05, sludge_weight: 0.02, move_weight: 0.20},
    energy: {effluent_weight: 0.5, energy_weight: 0.80, chemical_weight: 0.15, sludge_weight: 0.10, move_weight: 0.30},
  };
  const MPC_CONTROLS = [
    ["do_setpoint", "好氧 DO 设定", "mg/L", 3],
    ["internal_recirc", "内回流比", "—", 2],
    ["ras_ratio", "RAS 回流比", "—", 2],
    ["was_ratio", "WAS 排放比", "—", 3],
    ["pac_dose", "PAC 投加", "mg/L", 2],
  ];

  function mpcValue(value, digits = 2) {
    return Number.isFinite(Number(value)) ? Number(value).toFixed(digits) : "—";
  }

  function renderMpcResult(result) {
    const box = $("#mpc-result");
    if (!box) return;
    const solved = result.solved === true;
    const base = result.baseline || {};
    const cand = result.candidate || {};
    const statusText = solved ? "已求解 · 首步通过全厂复核" : `已回退 · ${result.status || "保持当前控制"}`;
    const reasons = Array.isArray(result.reasons) && result.reasons.length
      ? `<p class="hint" style="margin:12px 0 0">${result.reasons.map(esc).join("；")}</p>` : "";
    const rows = MPC_CONTROLS.map(([key, label, unit, digits]) => {
      const current = result.current_controls?.[key];
      const next = result.recommended_controls?.[key];
      return `<tr><td>${esc(label)}</td><td class="mono">${mpcValue(current, digits)} ${esc(unit)}</td><td class="mono"><b>${mpcValue(next, digits)} ${esc(unit)}</b></td></tr>`;
    }).join("");
    const stages = Array.isArray(result.plan) ? result.plan : [];
    const planText = stages.slice(0, 4).map((stage) => {
      const c = stage.controls || {};
      return `第 ${stage.stage} 段 ${mpcValue(stage.start_h, 0)}–${mpcValue(stage.end_h, 0)} h：DO ${mpcValue(c.do_setpoint, 2)} · PAC ${mpcValue(c.pac_dose, 1)}`;
    }).join("<br>");
    box.innerHTML = `
      <div class="metric-grid">
        <div class="metric ${solved ? "good" : "warn"}"><div class="k">${esc(statusText)}</div><div class="v">${solved ? "✓" : "↺"}<span class="u">${esc(result.method || "")}</span></div></div>
        <div class="metric"><div class="k">全厂目标函数变化</div><div class="v">${mpcValue(result.objective_improvement_pct, 2)}<span class="u">%</span></div></div>
        <div class="metric"><div class="k">求解 / 线性化</div><div class="v">${mpcValue(result.qp?.solver_time_ms, 0)}<span class="u">ms · ${esc(result.qp?.linearization_simulations)} 次仿真</span></div></div>
      </div>
      <p class="hint" style="margin:12px 0 4px">目标：${mpcValue(base.objective, 5)} → ${mpcValue(cand.objective, 5)}；预测时域 ${esc(result.horizon_h)} h，每段 ${esc(result.control_interval_h)} h；仅仿真 field_write=false。</p>
      <div style="overflow-x:auto;max-width:100%"><table class="data-table" style="width:100%;border-collapse:collapse;font-size:14px">
        <thead><tr><th style="text-align:left;padding:8px 10px">控制量</th><th style="text-align:left;padding:8px 10px">当前</th><th style="text-align:left;padding:8px 10px">建议首步</th></tr></thead>
        <tbody>${rows}</tbody>
      </table></div>
      <p class="hint" style="margin:10px 0 0">${planText}</p>
      ${reasons}
      <details style="margin-top:10px"><summary class="hint">查看完整求解证据（QP 维度、增益、逐项出水与审计边界）</summary><pre class="mono" style="white-space:pre-wrap;font-size:12px;overflow-x:auto">${esc(JSON.stringify(result, null, 2))}</pre></details>`;
    box.classList.remove("hidden");
  }

  const MPC_PRESET_LABELS = {quality: "水质优先", balanced: "均衡", energy: "节能优先", chemical: "药耗优先"};

  function renderMpcPareto(result) {
    const box = $("#mpc-result");
    if (!box) return;
    const points = Array.isArray(result.points) ? result.points : [];
    const solvedCount = points.filter((point) => point.solved).length;
    const frontCount = points.filter((point) => point.pareto_optimal).length;
    const selected = result.recommended_preset ? (MPC_PRESET_LABELS[result.recommended_preset] || result.recommended_preset) : "保持当前控制";
    const rows = points.map((point) => {
      const c = point.recommended_controls || {};
      const label = MPC_PRESET_LABELS[point.preset] || point.preset;
      const selectedMark = point.preset === result.recommended_preset ? " <b>· 推荐</b>" : "";
      const stateText = point.solved ? (point.pareto_optimal ? "前沿" : "被支配") : esc(point.status);
      return `<tr><td>${esc(label)}${selectedMark}</td><td class="mono">${stateText}</td><td class="mono">${mpcValue(point.improvement_pct, 1)}%</td><td class="mono">${mpcValue(point.reference_balanced_objective, 4)}</td><td class="mono">DO ${mpcValue(c.do_setpoint, 2)} · PAC ${mpcValue(c.pac_dose, 1)}</td></tr>`;
    }).join("");
    box.innerHTML = `
      <div class="metric-grid">
        <div class="metric ${solvedCount ? "good" : "warn"}"><div class="k">Pareto 推荐点</div><div class="v" style="font-size:20px">${esc(selected)}</div></div>
        <div class="metric"><div class="k">Pareto 前沿 / 通过复核</div><div class="v">${frontCount}<span class="u">前沿 · ${solvedCount}/${points.length} 已复核</span></div></div>
        <div class="metric"><div class="k">约束边界</div><div class="v" style="font-size:20px">仅仿真<span class="u">field_write=false</span></div></div>
      </div>
      <p class="hint" style="margin:12px 0 4px">${esc(result.selection_reason || "")}</p>
      <div style="overflow-x:auto"><table class="data-table" style="width:100%;border-collapse:collapse;font-size:14px">
        <thead><tr><th style="text-align:left;padding:8px 10px">权重预设</th><th style="text-align:left;padding:8px 10px">状态</th><th style="text-align:left;padding:8px 10px">目标改善</th><th style="text-align:left;padding:8px 10px">均衡评分</th><th style="text-align:left;padding:8px 10px">首步建议</th></tr></thead>
        <tbody>${rows}</tbody>
      </table></div>
      <details style="margin-top:10px"><summary class="hint">查看完整 Pareto 证据</summary><pre class="mono" style="white-space:pre-wrap;font-size:12px;overflow-x:auto">${esc(JSON.stringify(result, null, 2))}</pre></details>`;
    box.classList.remove("hidden");
  }

  async function solveMpcPareto() {
    if (state.mpcBusy) return;
    state.mpcBusy = true;
    applyRoleGates();
    const note = $("#mpc-note");
    if (note) note.textContent = "正在求解 4 个权重预设并逐一做情景复核…";
    try {
      const horizon = Number($("#mpc-horizon")?.value) || 48;
      const body = {
        name: `MPC Pareto · ${horizon} h`,
        model: "asm2d",
        horizon_h: horizon,
        stages: 4,
      };
      const result = await api("/api/v1/mpc/pareto", {method: "POST", body: JSON.stringify(body)});
      renderMpcPareto(result);
      if (note) note.textContent = result.recommended_preset ? `推荐点：${MPC_PRESET_LABELS[result.recommended_preset] || result.recommended_preset}；仅仿真建议。` : "没有预设通过复核，已保持当前控制。";
      toast(result.recommended_preset ? `Pareto 对比完成：推荐 ${MPC_PRESET_LABELS[result.recommended_preset] || result.recommended_preset}` : "Pareto 对比完成：无可行改进，保持当前控制");
    } catch (error) {
      if (note) note.textContent = `Pareto 求解失败：${error.message}`;
      toast(`Pareto 求解失败：${error.message}`, "error");
    } finally {
      state.mpcBusy = false;
      applyRoleGates();
    }
  }

  function renderAutolabResult(result) {
    const box = $("#autolab-result");
    if (!box) return;
    const variants = Array.isArray(result.variants) ? result.variants : [];
    const strategy = result.strategy_candidate || {};
    const accepted = strategy.status === "accepted";
    const baseline = result.baseline?.outcome || {};
    const bestName = result.best_variant || "无";
    const history = result.history_context || {};
    const historySummary = history.sampled_entries
      ? `历史归集样本 ${history.backfilled_entries ?? history.sampled_entries} 条${history.replay_variant ? `；已将 ${history.replay_source_entry} 的控制作为 ${history.replay_variant} 重新仿真` : history.replay_skipped_reason ? `；未重算：${history.replay_skipped_reason}` : ""}`
      : "暂无历史归集样本（可先点击上方「归集历史记录」再跑自动实验）";
    const variantRows = variants.slice().sort((a, b) => (a.rank || 99) - (b.rank || 99)).map((v) => {
      const o = v.outcome || {};
      return `<tr><td style="padding:6px 4px">${esc(v.name)}${v.pareto_optimal ? " · 前沿" : ""}</td><td class="mono" style="padding:6px 4px">#${esc(v.rank ?? "—")}</td><td class="mono" style="padding:6px 4px">${o.feasible ? "达标" : "越界"}</td><td class="mono" style="padding:6px 4px">${mpcValue(o.cost, 5)}</td><td class="mono" style="padding:6px 4px">${o.tn != null ? Number(o.tn).toFixed(2) : "—"}</td><td class="mono" style="padding:6px 4px">${mpcValue(v.delta_cost_pct, 1)}%</td></tr>`;
    }).join("");
    const checkRows = Array.isArray(strategy.checks) ? strategy.checks.map((c) => `<div class="hint" style="margin:4px 0">${c.passed ? "✓" : "✗"} ${esc(c.name)}：${esc(c.detail)}</div>`).join("") : "";
    box.innerHTML = `
      <div class="metric-grid">
        <div class="metric"><div class="k">自动实验假设 / 变体</div><div class="v">${(result.hypotheses || []).length}<span class="u">假设 · ${variants.length} 个变体</span></div></div>
        <div class="metric"><div class="k">最佳可行变体</div><div class="v" style="font-size:20px">${esc(bestName)}</div></div>
        <div class="metric ${accepted ? "good" : "warn"}"><div class="k">策略候选回归门</div><div class="v">${accepted ? "通过" : "拒绝"}<span class="u">${esc(strategy.status || "")} · ${strategy.benchmark?.length ?? 0} 情景</span></div></div>
      </div>
      <p class="hint" style="margin:12px 0 4px">基线成本 ${mpcValue(baseline.cost, 5)}；Pareto：${esc((result.pareto_front || []).join(", "))}；${esc(result.evidence_note || "")}</p>
      <p class="hint" style="margin:6px 0 4px" id="autolab-history-context">${esc(historySummary)}</p>
      <div style="max-width:100%"><table class="data-table" style="width:100%;table-layout:fixed;border-collapse:collapse;font-size:13px;overflow-wrap:anywhere">
        <colgroup><col style="width:34%"><col style="width:10%"><col style="width:12%"><col style="width:16%"><col style="width:12%"><col style="width:16%"></colgroup>
        <thead><tr><th style="text-align:left;padding:6px 4px">变体</th><th style="text-align:left;padding:6px 4px">排名</th><th style="text-align:left;padding:6px 4px">可行</th><th style="text-align:left;padding:6px 4px">成本</th><th style="text-align:left;padding:6px 4px">TN</th><th style="text-align:left;padding:6px 4px">成本变化</th></tr></thead>
        <tbody>${variantRows}</tbody>
      </table></div>
      <div style="margin-top:10px">${checkRows}${accepted ? `<p class="hint" style="margin:6px 0 0">策略候选已进入后续 AI 闭环候选：${esc(strategy.name || "")}</p>` : `<p class="hint" style="margin:6px 0 0">原因：${esc((strategy.reasons || []).join("；") || "回归门未通过")}</p>`}</div>
      <details style="margin-top:10px"><summary class="hint">查看完整自动实验证据（假设、Pareto、回归基准与知识 ID）</summary><pre class="mono" style="white-space:pre-wrap;font-size:12px;overflow-x:auto">${esc(JSON.stringify(result, null, 2))}</pre></details>`;
    box.classList.remove("hidden");
  }

  function renderKnowledge(entries) {
    const box = $("#knowledge-list");
    if (!box) return;
    const list = Array.isArray(entries) ? entries : [];
    if (!list.length) {
      box.innerHTML = `<p class="hint" style="margin:0">知识库暂无条目；运行自动实验或刷新后显示。</p>`;
    } else {
      box.innerHTML = `<div class="card-step"><h3>最近知识条目</h3><span class="card-note">${list.length} 条</span></div>${list.map((entry) => `<div class="ai-cycle-summary" style="margin-top:8px"><div class="row"><strong>${esc(entry.title)}</strong><span class="ai-badge">${esc(entry.kind)}</span></div><div class="hint" style="margin:4px 0 0">${esc(entry.summary)}</div></div>`).join("")}`;
    }
    box.classList.remove("hidden");
  }

  async function loadKnowledge() {
    try {
      const data = await api("/api/v1/knowledge?limit=6");
      state.knowledgeEntries = Array.isArray(data.entries) ? data.entries : [];
      renderKnowledge(state.knowledgeEntries);
      if (state.tab === "ai" && state.aiSub === "graph") loadKnowledgeGraph({ force: true });
    } catch (error) {
      toast(`加载知识库失败：${error.message}`, "error");
    }
  }

  async function backfillKnowledge() {
    if (state.knowledgeBusy) return;
    state.knowledgeBusy = true;
    applyRoleGates();
    const note = $("#autolab-note");
    if (note) note.textContent = "正在归集历史实验与 AI 闭环记录到知识库（只读复盘，不触发执行）…";
    try {
      const result = await api("/api/v1/knowledge/backfill", {
        method: "POST",
        body: JSON.stringify({limit: 50}),
      });
      await loadKnowledge();
      if (note) note.textContent = `历史归集完成：扫描实验 ${result.scanned_experiments} / 决策链 ${result.scanned_decision_cycles}，新增 ${result.inserted} 条，已存在跳过 ${result.skipped_existing} 条（审计 #${result.audit_seq}）。`;
      toast(`历史归集完成：新增 ${result.inserted} 条，跳过 ${result.skipped_existing} 条`);
    } catch (error) {
      if (note) note.textContent = `历史归集失败：${error.message}`;
      toast(`历史归集失败：${error.message}`, "error");
    } finally {
      state.knowledgeBusy = false;
      applyRoleGates();
    }
  }

  async function runAutolab() {
    if (state.autolabBusy) return;
    state.autolabBusy = true;
    applyRoleGates();
    const note = $("#autolab-note");
    if (note) note.textContent = "正在生成假设并跑 ASM2d 全厂变体与情景回归…";
    try {
      const body = {name: `自动实验 · ${new Date().toISOString().slice(0, 16)}`, model: "asm2d", duration_min: 1440};
      const result = await api("/api/v1/autolab/runs", {method: "POST", body: JSON.stringify(body)});
      renderAutolabResult(result);
      await loadKnowledge();
      const strategy = result.strategy_candidate || {};
      if (note) note.textContent = `自动实验完成：${result.variants?.length ?? 0} 个变体；策略候选 ${strategy.status || "—"}。`;
      toast(`自动实验完成：${result.best_variant || "无改进"} · 策略 ${strategy.status || "—"}`);
    } catch (error) {
      if (note) note.textContent = `自动实验失败：${error.message}`;
      toast(`自动实验失败：${error.message}`, "error");
    } finally {
      state.autolabBusy = false;
      applyRoleGates();
    }
  }

  async function solveMpc() {
    if (state.mpcBusy) return;
    state.mpcBusy = true;
    applyRoleGates();
    const note = $("#mpc-note");
    if (note) note.textContent = "正在全厂辨识并求解 QP（约 1–3 秒）…";
    try {
      const horizon = Number($("#mpc-horizon")?.value) || 48;
      const preset = MPC_PRESETS[$("#mpc-preset")?.value] || MPC_PRESETS.balanced;
      const body = {
        name: `MPC · ${horizon} h · ${$("#mpc-preset")?.value || "balanced"}`,
        model: "asm2d",
        horizon_h: horizon,
        stages: 4,
        objective: preset,
      };
      const result = await api("/api/v1/mpc/solve", {method: "POST", body: JSON.stringify(body)});
      renderMpcResult(result);
      if (note) note.textContent = result.solved ? "求解完成，首步已通过全厂复核；仅仿真建议。" : "已安全回退并保持当前控制；仅仿真建议。";
      toast(result.solved ? `MPC 求解完成：目标改善 ${mpcValue(result.objective_improvement_pct, 1)}%` : "MPC 未改善或求解失败，已保持当前控制");
    } catch (error) {
      if (note) note.textContent = `求解失败：${error.message}`;
      toast(`MPC 求解失败：${error.message}`, "error");
    } finally {
      state.mpcBusy = false;
      applyRoleGates();
    }
  }


  // ===================== 通用小工具：复制 / 紧凑 / 回到顶部 / 命令面板 =====================
  async function copyToClipboard(text, okMessage = "已复制到剪贴板") {
    const value = String(text || "");
    try {
      if (navigator.clipboard && window.isSecureContext) {
        await navigator.clipboard.writeText(value);
      } else {
        const area = document.createElement("textarea");
        area.value = value;
        area.setAttribute("readonly", "");
        area.style.position = "fixed";
        area.style.opacity = "0";
        document.body.appendChild(area);
        area.select();
        const ok = document.execCommand("copy");
        area.remove();
        if (!ok) throw new Error("copy rejected");
      }
      toast(okMessage);
      return true;
    } catch (_) {
      toast("复制失败，请手动选择文本复制", "error");
      return false;
    }
  }

  function experimentSummaryText() {
    const exp = state.exp;
    if (!exp) return "";
    const result = exp.result || {};
    const effluent = result.effluent || result.asm2d?.effluent || {};
    const pick = (value, digits = 2) => (value === null || value === undefined || !Number.isFinite(Number(value)) ? "—" : fmt(Number(value), digits));
    const lines = [
      "AquaPilot 实验摘要",
      `实验: ${exp.name || "未命名"} (${exp.id || state.activeId || "—"})`,
      `状态: ${statusLabel(exp.status)} · 模型: ${exp.model || state.model || "—"}`,
      `时长: ${pick((Number(exp.spec?.duration_min ?? exp.duration_min ?? 0)) / 60, 1)} h · 进度: ${pick(exp.progress_pct ?? (Number.isFinite(Number(exp.progress)) ? Number(exp.progress) * 100 : null), 1)}%`,
      `出水: COD ${pick(effluent.cod, 1)} / NH4-N ${pick(effluent.nh4_n, 2)} / TN ${pick(effluent.tn, 2)} / TP ${pick(effluent.tp, 2)} / SS ${pick(effluent.ss, 1)} mg/L`,
      `页面: ${TAB_TITLES[state.tab] || state.tab} · 生成时间: ${new Date().toLocaleString()}`,
    ];
    if (state.aiDetail) {
      lines.push(`AI 闭环: ${state.aiDetail.name || state.aiDetail.id || "—"} · ${Number(state.aiDetail.cycles_completed) || 0}/${Number(state.aiDetail.cycles_requested) || 0} 周期`);
    }
    return lines.join("\n");
  }

  async function copyExpSummary() {
    if (!state.exp) { toast("当前没有可复制的实验", "warn"); return; }
    await copyToClipboard(experimentSummaryText(), "实验摘要已复制");
  }

  async function copyExpId() {
    const id = state.exp?.id || state.activeId;
    if (!id) { toast("当前没有实验 ID", "warn"); return; }
    await copyToClipboard(id, "实验 ID 已复制");
  }

  function applyCompact(on) {
    state.compact = Boolean(on);
    document.documentElement.classList.toggle("compact", state.compact);
    try { localStorage.setItem("aquapilot-compact", state.compact ? "1" : "0"); } catch (_) {}
  }

  function toggleCompact() {
    applyCompact(!state.compact);
    toast(state.compact ? "已切换紧凑模式：间距收紧，信息密度更高" : "已恢复舒适模式");
  }

  async function refreshCurrentTab() {
    const tab = state.tab;
    if (tab === "results" && state.activeId) {
      await loadDetail(state.activeId, true);
    } else if (tab === "ai") {
      if (state.aiSub === "graph") await loadKnowledgeGraph({ force: true });
      else await Promise.all([loadAiCycles(), loadAiPlanPreview({ force: true })]);
      if (state.aiSub === "lab") await loadKnowledge();
    } else if (tab === "industrial") {
      await loadIndustrial({ force: true });
    } else if (tab === "bench") {
      await loadBenchTab({ force: true });
    } else if (tab === "est") {
      await loadEstimationTab();
    } else if (tab === "studies") {
      refreshStudies();
      renderStudyBase();
    } else if (tab === "topology") {
      renderFlow();
      renderInspector();
      renderStageChips();
    } else if (tab === "run") {
      refreshQueue();
    } else if (tab === "ml") {
      await loadMlTab({ quiet: true });
    }
    if (state.aiSub === "graph" && tab === "ai") { /* 已在上面刷新 */ }
    toast(`已刷新：${TAB_TITLES[tab] || tab}`);
  }

  function refreshPageForShortcut() {
    refreshCurrentTab().catch(() => {});
  }

  function buildCommands() {
    const cmds = [];
    TAB_NAMES.forEach((tab, index) => {
      cmds.push({
        group: "页面",
        label: TAB_TITLES[tab],
        hint: `切换顶部页签 · 快捷键 ${index + 1}`,
        keywords: `tab ${tab} ${TAB_TITLES[tab]}`,
        run: () => switchTab(tab),
      });
    });
    const aiLabels = { graph: "AI · 知识图谱", plan: "AI · 任务与启动", lab: "AI · 优化与自动实验", replay: "AI · 闭环回放" };
    AI_SUBS.forEach((sub) => cmds.push({
      group: "AI 闭环", label: aiLabels[sub], hint: "切换到 AI 分区", keywords: `ai ${sub} ${aiLabels[sub]}`,
      run: () => { switchTab("ai"); switchAiSub(sub); },
    }));
    const indLabels = { safety: "工业 · 现场安全", assets: "工业 · 资产运维", gateway: "工业 · 网关与连接" };
    IND_SUBS.forEach((sub) => cmds.push({
      group: "工业网关", label: indLabels[sub], hint: "切换到工业分区", keywords: `industrial ${sub} ${indLabels[sub]}`,
      run: () => { switchTab("industrial"); switchIndSub(sub); },
    }));
    const benchLabels = { bench: "基准 · 严格基准对照", data: "基准 · 导入数据并体检", calib: "基准 · AI 自动标定" };
    BENCH_SUBS.forEach((sub) => cmds.push({
      group: "基准标定", label: benchLabels[sub], hint: "切换到基准分区", keywords: `bench ${sub} ${benchLabels[sub]}`,
      run: () => { switchTab("bench"); switchBenchSub(sub); },
    }));
    const mlLabels = { data: "ML · 数据集与划分", train: "ML · 训练与评估", registry: "ML · 模型注册表", flow: "ML · 可视化流程编排" };
    ML_SUBS.forEach((sub) => cmds.push({
      group: "ML 实验室", label: mlLabels[sub], hint: "切换到 ML 分区", keywords: `ml dataset train mlp neural 神经网络 训练 测试集 划分 注册 编排 workflow ${sub}`,
      run: () => { switchTab("ml"); switchMlSub(sub); },
    }));
    cmds.push({ group: "快捷入口", label: "新建合成数据集并训练 MLP", hint: "ML 实验室：生成示例数据 → MLP 训练", keywords: "ml synthetic mlp 神经网络 训练 合成", run: async () => { switchTab("ml"); switchMlSub("data"); await loadMlDatasets(); } });
    cmds.push(
      { group: "工具", label: "刷新当前页", hint: "重新拉取当前页签的数据", keywords: "refresh reload 刷新", run: () => refreshPageForShortcut() },
      { group: "工具", label: state.compact ? "切换舒适模式" : "切换紧凑模式", hint: "收紧间距，提高信息密度（记忆在本机）", keywords: "compact density 紧凑 密度", run: () => { toggleCompact(); } },
      { group: "工具", label: "回到顶部", hint: "平滑滚动回页面顶部", keywords: "top scroll 顶部", run: () => window.scrollTo({ top: 0, behavior: "smooth" }) },
      { group: "工具", label: "复制当前实验摘要", hint: state.exp ? "复制当前实验状态与出水指标" : "当前没有实验（可在结果页运行后使用）", keywords: "copy summary 摘要 复制", run: () => { copyExpSummary(); } },
      { group: "工具", label: "复制当前实验 ID", hint: state.exp ? "复制当前实验 ID" : "当前没有实验", keywords: "copy id 复制", run: () => { copyExpId(); } },
      { group: "工具", label: "渲染与画质设置", hint: "GPU 自适应：分辨率 / 阴影 / SSAO / GTAO / 抗锯齿 / 泛光 / 物理与特效", keywords: "render quality graphics gpu 画质 渲染 清晰 帧率 抗锯齿 阴影", run: () => openRenderDialog() },
      { group: "工具", label: "投放示踪浮球", hint: "cannon-es 物理引擎向池体投放 3 枚示踪浮球", keywords: "physics buoy cannon 物理 浮球 示踪 投放", run: () => { const r = window.AquaPhysics?.drop?.(3); toast(r?.ok ? `已投放示踪浮球（当前 ${r.bodies} 枚刚体）` : "物理引擎尚未就绪", r?.ok ? "info" : "warn"); } },
      { group: "工具", label: "物理脉冲扰动", hint: "给池内刚体切向冲量并触发水花与涟漪", keywords: "physics impulse 物理 脉冲 扰动 水花 涟漪", run: () => { const r = window.AquaPhysics?.impulse?.(1); toast(r?.ok ? "已施加池体脉冲冲量" : "物理引擎尚未就绪", r?.ok ? "info" : "warn"); } },
      { group: "工具", label: "打开 API 文档", hint: "在新标签页查看 OpenAPI / Swagger", keywords: "api swagger openapi 文档", run: () => window.open("/api/docs", "_blank", "noopener") },
      { group: "快捷入口", label: "新建实验", hint: "去运行实验页开始一次新实验", keywords: "new experiment 运行 新建", run: () => { switchTab("run"); $("#exp-name")?.focus(); } },
      { group: "快捷入口", label: "导入数据集并体检", hint: "去基准标定的数据体检分区", keywords: "dataset csv import 数据", run: () => { switchTab("bench"); switchBenchSub("data"); requestAnimationFrame(() => $("#ds-csv")?.focus()); } },
      { group: "快捷入口", label: "自动实验与策略回归", hint: "去 AI 的优化与自动实验分区", keywords: "autolab knowledge 自动 实验 知识", run: () => { switchTab("ai"); switchAiSub("lab"); } },
      { group: "快捷入口", label: "启动新 AI 闭环", hint: "去 AI 的任务与启动分区", keywords: "ai launch 启动 闭环", run: () => { switchTab("ai"); switchAiSub("plan"); requestAnimationFrame(() => $("#ai-launch")?.scrollIntoView({ behavior: "smooth", block: "start" })); } },
      { group: "快捷入口", label: "切换游客/账号面板", hint: "打开登录、注册或退出面板", keywords: "account login register 登录 注册", run: () => { const btn = $("#account-btn"); if (btn && !btn.classList.contains("hidden")) btn.click(); else if ($("#account-dialog")) openAccountDialog?.(); else toast("当前账号功能未启用"); } }
    );
    return cmds;
  }

  function renderCommandList() {
    const list = $("#command-list");
    const input = $("#command-input");
    if (!list || !input) return;
    const query = input.value.trim().toLowerCase();
    const all = buildCommands();
    const filtered = all.filter((item) => !query || `${item.label} ${item.hint || ""} ${item.keywords || ""} ${item.group}`.toLowerCase().includes(query));
    state.commandResults = filtered;
    if (state.commandActive >= filtered.length) state.commandActive = Math.max(0, filtered.length - 1);
    if (!filtered.length) {
      list.innerHTML = `<div class="command-empty">没有匹配的页面或动作，试试：图谱 / 标定 / 紧凑 / 摘要</div>`;
      return;
    }
    let lastGroup = "";
    const rows = [];
    filtered.forEach((item, index) => {
      if (item.group !== lastGroup) {
        rows.push(`<div class="command-group">${esc(item.group)}</div>`);
        lastGroup = item.group;
      }
      const active = index === state.commandActive;
      rows.push(`<button class="command-item ${active ? "active" : ""}" type="button" role="option" aria-selected="${active ? "true" : "false"}" data-command-idx="${index}">
        <span class="ci-main"><b>${esc(item.label)}</b><small>${esc(item.hint || "")}</small></span>
        <span class="ci-enter">↵</span>
      </button>`);
    });
    list.innerHTML = rows.join("");
    list.querySelector(`[data-command-idx="${state.commandActive}"]`)?.scrollIntoView({ block: "nearest" });
  }

  function openCommandPalette(prefill = "") {
    const dialog = $("#command-dialog");
    const input = $("#command-input");
    if (!dialog || !input) return;
    if (typeof dialog.showModal === "function") {
      if (!dialog.open) dialog.showModal();
    } else {
      dialog.setAttribute("open", "");
    }
    input.value = prefill || "";
    state.commandActive = 0;
    renderCommandList();
    requestAnimationFrame(() => { input.focus(); input.select(); });
  }

  function closeCommandPalette() {
    const dialog = $("#command-dialog");
    if (!dialog) return;
    if (typeof dialog.close === "function" && dialog.open) dialog.close();
    else dialog.removeAttribute("open");
  }

  function executeCommand(index) {
    const item = state.commandResults?.[Number(index)];
    if (!item) return;
    closeCommandPalette();
    try { item.run(); } catch (error) { toast(`命令执行失败：${error.message || error}`, "error"); }
  }

  /* ============================================================
     v0.2.34 RENDER QUALITY UI (GPU adaptive presets + advanced panel)
     ============================================================ */
  const RENDER_MODE_TEXT = { auto: "自动", low: "低", medium: "均衡", high: "高", ultra: "极致", custom: "自定义" };
  let renderQualityBound = false;
  let renderLiveTimer = 0;
  const renderApi = () => window.AquaRender || null;
  const renderNum = (n, digits = 2) => (Number.isFinite(Number(n)) ? Number(n).toFixed(digits) : "—");
  const renderInt = (n) => (Number.isFinite(Number(n)) ? Math.round(Number(n)).toLocaleString("zh-CN") : "—");
  function renderStateSummary(st) {
    if (!st) return "检测中";
    return st.mode === "auto" ? `自动 → ${st.presetLabel}` : (RENDER_MODE_TEXT[st.mode] || st.mode);
  }
  function syncRenderFab(st) {
    const fab = $("#render-open");
    const badge = $("#render-badge");
    if (!fab || !badge) return;
    if (!st) {
      badge.textContent = "检测中";
      fab.title = "渲染与画质设置 · 正在探测 GPU";
      return;
    }
    const short = st.mode === "auto" ? "自动" : (RENDER_MODE_TEXT[st.resolved] || "自定义");
    badge.textContent = short;
    fab.title = `渲染与画质：${renderStateSummary(st)} · ${st.gpu.tierLabel} · ${st.gpu.renderer}`;
    fab.setAttribute("aria-label", `打开渲染与画质设置，当前 ${renderStateSummary(st)}`);
    fab.classList.toggle("tier-high", st.resolved === "high");
    fab.classList.toggle("tier-ultra", st.resolved === "ultra" || st.mode === "custom");
  }
  function setRenderInput(id, value) {
    const el = document.getElementById(id);
    if (!el || document.activeElement === el) return;
    if (el.type === "checkbox") el.checked = Boolean(value);
    else if (String(el.value) !== String(value)) el.value = String(value);
  }
  function setRenderOutput(id, text) {
    const el = document.getElementById(id);
    if (el && el.textContent !== text) el.textContent = text;
  }
  function syncRenderDialog(st) {
    if (!st) {
      const name = $("#render-gpu-name");
      const meta = $("#render-gpu-meta");
      const badge = $("#render-gpu-badge");
      if (name) name.textContent = "3D 渲染模块尚未加载或浏览器不支持 WebGL";
      if (meta) meta.textContent = "请在支持 WebGL2 的浏览器中打开；控制台其余功能不受影响。";
      if (badge) { badge.textContent = "等待"; badge.className = "render-gpu-badge"; }
      return;
    }
    const gpu = st.gpu || {};
    const badge = $("#render-gpu-badge");
    if (badge) {
      badge.textContent = gpu.tierLabel || "WebGL";
      badge.className = `render-gpu-badge ${gpu.software ? "software" : (gpu.available ? "gpu" : "")}`.trim();
    }
    const name = $("#render-gpu-name");
    if (name) name.textContent = gpu.renderer || "Unknown WebGL";
    const meta = $("#render-gpu-meta");
    const bits = [];
    bits.push(gpu.webgl2 ? "WebGL2" : "WebGL1/不可用");
    if (gpu.vendor) bits.push(`厂商 ${gpu.vendor}`);
    if (gpu.maxTextureSize) bits.push(`最大纹理 ${renderInt(gpu.maxTextureSize)}`);
    if (gpu.maxSamples) bits.push(`MSAA ${gpu.maxSamples}×`);
    bits.push(`各向异性上限 ${gpu.maxAnisotropy || 1}×`);
    if (gpu.deviceMemory) bits.push(`内存约 ${gpu.deviceMemory} GB`);
    if (gpu.cores) bits.push(`${gpu.cores} 线程`);
    bits.push(`DPR ${gpu.dpr || 1}`);
    bits.push(`自动建议 → ${gpu.autoLabel || "低"}`);
    if (meta) meta.textContent = bits.join(" · ");
    const warn = $("#render-software-warn");
    if (warn) warn.classList.toggle("hidden", !gpu.software);
    const autoHint = $("#render-auto-hint");
    if (autoHint) autoHint.textContent = st.mode === "auto" ? `当前 → ${st.presetLabel}` : `建议 → ${gpu.autoLabel || "低"}`;
    const autoDesc = $("#render-auto-desc");
    if (autoDesc) autoDesc.textContent = `按 GPU 与设备自动选择，当前 → ${st.mode === "auto" ? st.presetLabel : (gpu.autoLabel || "低")}`;
    $$("[data-render-mode]").forEach((b) => {
      const active = st.mode === b.dataset.renderMode;
      b.classList.toggle("active", active);
      b.setAttribute("aria-pressed", active ? "true" : "false");
    });
    const liveMode = $("#render-live-mode");
    if (liveMode) liveMode.textContent = `${renderStateSummary(st)}${st.adaptiveOn && st.adaptiveFactor < 0.999 ? ` · 帧率保护 ×${renderNum(st.adaptiveFactor, 2)}` : ""}`;
    const eff = st.effective || {};
    const liveRes = $("#render-live-res");
    if (liveRes) {
      liveRes.textContent = eff.width > 0 ? `${eff.width}×${eff.height} · ×${renderNum(eff.pixelRatio, 2)}` : "尚未渲染";
      liveRes.title = eff.width > 0 ? `CSS ${eff.cssWidth}×${eff.cssHeight} · 像素比 ${renderNum(eff.pixelRatio, 2)} · ${renderNum((eff.pixels || 0) / 1e6, 2)} MP` : "";
    }
    const liveFps = $("#render-live-fps");
    if (liveFps) liveFps.textContent = st.stats && st.stats.fps ? `${st.stats.fps} FPS` : "—";
    const liveStats = $("#render-live-stats");
    if (liveStats) liveStats.textContent = st.stats && st.stats.calls ? `${renderInt(st.stats.calls)} / ${renderInt(st.stats.triangles)}` : "—";
    const v = st.values || {};
    setRenderInput("render-scale", v.pixelScale);
    setRenderInput("render-cap", String(v.maxPR));
    setRenderInput("render-adaptive", st.adaptivePref);
    setRenderInput("render-detail", String(v.detail));
    setRenderInput("render-particles", String(v.particles));
    setRenderInput("render-aniso", String(v.aniso));
    setRenderInput("render-shadow-size", String(v.shadowSize));
    setRenderInput("render-shadow-refresh", String(v.shadowRefresh));
    setRenderInput("render-ao", v.ao);
    setRenderInput("render-aa", v.aa);
    setRenderInput("render-bloom-strength", v.bloomStrength);
    setRenderInput("render-bloom-radius", v.bloomRadius);
    setRenderInput("render-bloom-threshold", v.bloomThreshold);
    setRenderInput("render-env", v.envIntensity);
    setRenderInput("render-exposure", v.exposure);
    setRenderOutput("render-scale-out", `${renderNum(v.pixelScale, 2)}×`);
    setRenderOutput("render-bloom-strength-out", renderNum(v.bloomStrength, 2));
    setRenderOutput("render-bloom-radius-out", renderNum(v.bloomRadius, 2));
    setRenderOutput("render-bloom-threshold-out", renderNum(v.bloomThreshold, 2));
    setRenderOutput("render-env-out", renderNum(v.envIntensity, 2));
    setRenderOutput("render-exposure-out", renderNum(v.exposure, 2));
    syncFxDialog(st);
  }
  function syncFxDialog(st) {
    const p = window.AquaPhysics?.getState?.();
    const fx = (st && st.fx) || (p && p.fx) || {};
    const engine = document.getElementById("physics-engine");
    if (engine) engine.textContent = p?.loaded ? `${p.engine} ${p.version}` : "cannon-es 未加载";
    const stats = document.getElementById("physics-stats");
    if (stats) stats.textContent = p ? `${p.scene || "—"} · 刚体 ${p.bodies}/${p.targetBodies} · 池 ${p.pools} · 碰撞 ${p.collisions} · 涟漪 ${p.ripples}` : "等待 3D 场景初始化";
    const chip = document.getElementById("render-fx-chip");
    if (chip) chip.textContent = fx.override === null || fx.override === undefined ? "跟随档位" : (fx.cinematic ? "手动开启" : "手动关闭");
    const sum = document.getElementById("render-fx-summary");
    if (sum) sum.textContent = fx.cinematic ? "已开启 · 体积光束 + 水体高光 + 电影调色" : "基础模式 · 物理浮球开启，电影化后期关闭";
    const detail = document.getElementById("render-fx-detail");
    if (detail) detail.textContent = fx.cinematic ? "体积光束 · 水体 Fresnel/高光 · 暗角/颗粒/色散调色" : "低/均衡档保持轻量；切到高/极致或手动勾选启用";
    const cb = document.getElementById("render-fx-cinematic");
    if (cb && document.activeElement !== cb) cb.checked = Boolean(fx.cinematic);
    [document.getElementById("physics-drop"), document.getElementById("physics-impulse"), document.getElementById("physics-reset")].forEach((b) => { if (b) b.disabled = !(p && p.loaded); });
  }
  function syncRenderQualityUI(st) {
    syncRenderFab(st || renderApi()?.getState?.() || null);
    const dialog = $("#render-dialog");
    if (dialog && dialog.open) syncRenderDialog(st || renderApi()?.getState?.() || null);
  }
  function openRenderDialog() {
    const dialog = $("#render-dialog");
    if (!dialog) return;
    bindRenderQualityUI();
    syncRenderDialog(renderApi()?.getState?.() || null);
    if (!dialog.open) dialog.showModal();
    clearInterval(renderLiveTimer);
    renderLiveTimer = setInterval(() => {
      if (!dialog.open) { clearInterval(renderLiveTimer); return; }
      syncRenderDialog(renderApi()?.getState?.() || null);
    }, 700);
  }
  function closeRenderDialog() {
    const dialog = $("#render-dialog");
    clearInterval(renderLiveTimer);
    if (dialog && dialog.open) dialog.close();
  }
  function applyRenderControlPatch(patch) {
    const api = renderApi();
    if (!api) { toast("3D 渲染模块尚未初始化，请稍后再试", "warn"); return; }
    const st = api.setCustom(patch);
    syncRenderQualityUI(st);
  }
  function bindRenderQualityUI() {
    if (renderQualityBound) return;
    renderQualityBound = true;
    const dialog = $("#render-dialog");
    $("#render-open")?.addEventListener("click", openRenderDialog);
    $("#render-close")?.addEventListener("click", closeRenderDialog);
    $("#render-done")?.addEventListener("click", closeRenderDialog);
    dialog?.addEventListener("close", () => clearInterval(renderLiveTimer));
    dialog?.addEventListener("click", (event) => { if (event.target === dialog) closeRenderDialog(); });
    $$("[data-render-mode]").forEach((btn) => btn.addEventListener("click", () => {
      const api = renderApi();
      if (!api) { toast("3D 渲染模块尚未初始化", "warn"); return; }
      const st = api.setMode(btn.dataset.renderMode);
      syncRenderQualityUI(st);
    }));
    $("#render-reset")?.addEventListener("click", () => {
      const api = renderApi();
      if (!api) return;
      const st = api.reset();
      syncRenderQualityUI(st);
      toast("已恢复自动画质", "info");
    });
    const rangeBindings = [
      ["render-scale", (v) => ({ pixelScale: v })],
      ["render-bloom-strength", (v) => ({ bloomStrength: v })],
      ["render-bloom-radius", (v) => ({ bloomRadius: v })],
      ["render-bloom-threshold", (v) => ({ bloomThreshold: v })],
      ["render-env", (v) => ({ envIntensity: v })],
      ["render-exposure", (v) => ({ exposure: v })],
    ];
    rangeBindings.forEach(([id, make]) => {
      const el = document.getElementById(id);
      el?.addEventListener("input", () => {
        const outId = `${id}-out`;
        const out = document.getElementById(outId);
        if (out) out.textContent = id === "render-scale" ? `${renderNum(el.value, 2)}×` : renderNum(el.value, 2);
      });
      el?.addEventListener("change", () => applyRenderControlPatch(make(Number(el.value))));
    });
    const selectBindings = [
      ["render-cap", "maxPR", Number],
      ["render-detail", "detail", Number],
      ["render-particles", "particles", Number],
      ["render-aniso", "aniso", Number],
      ["render-shadow-size", "shadowSize", Number],
      ["render-shadow-refresh", "shadowRefresh", Number],
      ["render-ao", "ao", String],
      ["render-aa", "aa", String],
    ];
    selectBindings.forEach(([id, key, cast]) => {
      document.getElementById(id)?.addEventListener("change", (event) => applyRenderControlPatch({ [key]: cast(event.target.value) }));
    });
    $("#render-adaptive")?.addEventListener("change", (event) => {
      const api = renderApi();
      if (!api) return;
      const st = api.setAdaptive(Boolean(event.target.checked));
      syncRenderQualityUI(st);
    });
    $("#physics-drop")?.addEventListener("click", () => {
      const r = window.AquaPhysics?.drop?.(3);
      if (!r?.ok) { toast("物理引擎尚未就绪", "warn"); return; }
      toast(`已投放示踪浮球（当前 ${r.bodies} 枚刚体）`, "info");
      syncRenderDialog(renderApi()?.getState?.() || null);
    });
    $("#physics-impulse")?.addEventListener("click", () => {
      const r = window.AquaPhysics?.impulse?.(1);
      if (!r?.ok) { toast("物理引擎尚未就绪", "warn"); return; }
      toast("已施加池体脉冲冲量，查看浮球碰撞与水花涟漪", "info");
      syncRenderDialog(renderApi()?.getState?.() || null);
    });
    $("#physics-reset")?.addEventListener("click", () => {
      const r = window.AquaPhysics?.reset?.();
      if (!r?.ok) { toast("物理引擎尚未就绪", "warn"); return; }
      toast("已重置全部示踪浮球", "info");
      syncRenderDialog(renderApi()?.getState?.() || null);
    });
    $("#render-fx-cinematic")?.addEventListener("change", (event) => {
      const api = renderApi();
      if (!api?.setFx) return;
      const st = api.setFx(Boolean(event.target.checked));
      syncRenderQualityUI(st);
      toast(event.target.checked ? "已开启电影化高级特效" : "已关闭电影化高级特效", "info");
    });
    window.addEventListener("aquapilot:physics", (event) => {
      const dialog = $("#render-dialog");
      if (dialog && dialog.open) syncFxDialog(renderApi()?.getState?.() || null);
    });
    window.addEventListener("aquapilot:render", (event) => syncRenderQualityUI(event.detail));
    window.addEventListener("aquapilot:renderstats", (event) => syncRenderQualityUI(event.detail));
    syncRenderFab(renderApi()?.getState?.() || null);
    setTimeout(() => syncRenderFab(renderApi()?.getState?.() || null), 150);
    setTimeout(() => { const st = renderApi()?.getState?.(); if (st && st.ready) syncRenderFab(st); }, 1400);
  }

  function bindGlobalTools() {
    try { if (localStorage.getItem("aquapilot-compact") === "1") applyCompact(true); } catch (_) {}
    $("#quick-open")?.addEventListener("click", () => openCommandPalette());
    $("#command-dialog")?.addEventListener("click", (event) => { if (event.target === $("#command-dialog")) closeCommandPalette(); });
    $("#command-input")?.addEventListener("input", () => { state.commandActive = 0; renderCommandList(); });
    $("#command-input")?.addEventListener("keydown", (event) => {
      if (event.key === "ArrowDown") {
        event.preventDefault();
        const n = state.commandResults?.length || 0;
        if (n) { state.commandActive = (state.commandActive + 1) % n; renderCommandList(); }
      } else if (event.key === "ArrowUp") {
        event.preventDefault();
        const n = state.commandResults?.length || 0;
        if (n) { state.commandActive = (state.commandActive - 1 + n) % n; renderCommandList(); }
      } else if (event.key === "Enter") {
        event.preventDefault();
        executeCommand(state.commandActive);
      }
    });
    $("#command-list")?.addEventListener("click", (event) => {
      const item = event.target.closest("[data-command-idx]");
      if (item) executeCommand(item.dataset.commandIdx);
    });
    $("#command-list")?.addEventListener("mousemove", (event) => {
      const item = event.target.closest("[data-command-idx]");
      if (!item) return;
      const idx = Number(item.dataset.commandIdx);
      if (idx !== state.commandActive) { state.commandActive = idx; renderCommandList(); }
    });
    document.addEventListener("keydown", (event) => {
      const target = event.target;
      const typing = target && (/^(INPUT|TEXTAREA|SELECT)$/.test(target.tagName || "") || target.isContentEditable);
      if ((event.ctrlKey || event.metaKey) && String(event.key).toLowerCase() === "k") {
        event.preventDefault();
        openCommandPalette();
        return;
      }
      if (event.key === "Escape") {
        const dialog = $("#command-dialog");
        if (dialog && dialog.open) closeCommandPalette();
        return;
      }
      if (!typing && !event.ctrlKey && !event.metaKey && !event.altKey && /^[1-9]$/.test(event.key) && !document.querySelector("dialog[open]")) {
        switchTab(TAB_NAMES[Number(event.key) - 1]);
      }
    });
    const backTop = $("#back-to-top");
    backTop?.addEventListener("click", () => window.scrollTo({ top: 0, behavior: "smooth" }));
    const updateBackTop = () => backTop?.classList.toggle("hidden", window.scrollY < 480);
    window.addEventListener("scroll", updateBackTop, { passive: true });
    updateBackTop();
    bindRenderQualityUI();
    $("#copy-exp-id")?.addEventListener("click", copyExpId);
    $("#copy-exp-summary")?.addEventListener("click", copyExpSummary);
    $$("[data-ai-sub]").forEach((button) => button.addEventListener("click", () => switchAiSub(button.dataset.aiSub)));
    $$("[data-ind-sub]").forEach((button) => button.addEventListener("click", () => switchIndSub(button.dataset.indSub)));
    $$("[data-bench-sub]").forEach((button) => button.addEventListener("click", () => switchBenchSub(button.dataset.benchSub)));
    $$("[data-ml-sub]").forEach((button) => button.addEventListener("click", () => switchMlSub(button.dataset.mlSub)));
    bindMlEvents();
    $$("[data-graph-filter]").forEach((button) => button.addEventListener("click", () => {
      state.graphFilter = button.dataset.graphFilter || "all";
      $$("[data-graph-filter]").forEach((b) => b.classList.toggle("active", b === button));
      applyGraphView({ fit: true });
    }));
    $("#graph-search")?.addEventListener("input", () => applyGraphView({ fit: false }));
    $("#graph-node-select")?.addEventListener("change", (event) => {
      const id = event.target.value;
      if (id) selectGraphNode(id, { focus: true });
      else {
        state.graphSelected = null;
        state.graphCy?.elements().unselect();
        renderGraphDetail(null);
      }
    });
    $("#graph-fit")?.addEventListener("click", () => fitGraph(true));
    $("#graph-layout")?.addEventListener("click", () => layoutKnowledgeGraph());
    $("#graph-export")?.addEventListener("click", () => exportKnowledgeGraph());
    $("#graph-refresh")?.addEventListener("click", () => loadKnowledgeGraph({ force: true }));
    $("#graph-detail")?.addEventListener("click", (event) => {
      const button = event.target.closest("[data-graph-action]");
      if (!button) return;
      const action = state.graphActions?.[Number(button.dataset.graphAction)];
      if (!action) return;
      if (action.kind === "bridge") {
        if (window.__aquapilotBridge?.select) window.__aquapilotBridge.select(action.value, { tab: action.tab || "topology", scroll: true });
      } else if (action.kind === "tab") {
        switchTab(action.value);
      } else if (action.kind === "ai-sub") {
        switchTab("ai");
        switchAiSub(action.value);
      } else if (action.kind === "ai-replay") {
        switchTab("ai");
        switchAiSub("replay");
        if (action.value) { selectAiCycle(action.value).catch(() => {}); }
      } else if (action.kind === "refresh-graph") {
        loadKnowledgeGraph({ force: true });
      }
    });
    // 子导航按钮与表单仍保留在 DOM 中；初始状态与 HTML 默认一致。
    switchAiSub(state.aiSub, { keepScroll: true });
    switchIndSub(state.indSub);
    switchBenchSub(state.benchSub);
  }

  // ===================== 工艺知识图谱（Cytoscape.js 离线内联） =====================
  const GRAPH_KIND_LABEL = {
    process: "工艺单元", control: "控制与 KPI", ai: "AI 闭环", knowledge: "知识 / 策略",
  };
  const GRAPH_REACTOR_PRINCIPLE = {
    anaerobic: "厌氧区：聚磷菌释磷并吸收挥发性脂肪酸，为后续好氧过量吸磷创造条件；同时承担部分水解酸化。",
    anoxic: "缺氧区：反硝化菌以进水碳源将硝酸盐/亚硝酸盐还原为氮气，实现总氮去除；需平衡内回流与碳源。",
    aerobic: "好氧区：硝化菌把氨氮氧化为硝酸盐，聚磷菌过量吸磷；曝气 KLa 决定溶解氧水平与曝气能耗。",
  };
  const GRAPH_AI_STAGES = [
    ["observe", "01 感知", "读取在线仪表与工况，先确认真实数据是否可信。"],
    ["estimate", "02 估计", "EKF 与软测量补齐不可测状态，识别传感器漂移/卡死。"],
    ["forecast", "03 预测", "预测未来周期的出水与能耗，提前识别越界风险。"],
    ["plan", "04 规划", "在安全包络内生成 KLa、回流与药耗候选方案。"],
    ["verify", "05 护栏", "硬约束、联锁、限速与影子复核，拒绝越界动作。"],
    ["execute", "06 执行", "仅仿真内运行，或按现场策略写入并预留回滚点。"],
    ["audit", "07 审计", "逐条记录参数、依据、审批与写入结果，可回放。"],
    ["review", "08 复盘", "对比结果与目标，沉淀可复用经验到复盘知识库。"],
  ];

  function graphMetric(value, unit = "", digits = 2) {
    if (value === null || value === undefined || value === "") return "—";
    const n = Number(value);
    return Number.isFinite(n) ? `${fmt(n, digits)}${unit}` : "—";
  }

  function graphShort(text, max = 18) {
    const s = String(text || "").replace(/\s+/g, " ").trim();
    return s.length > max ? `${s.slice(0, max)}…` : s;
  }

  function graphPick(obj, keys) {
    if (!obj || typeof obj !== "object") return undefined;
    for (const key of keys) if (obj[key] !== undefined && obj[key] !== null) return obj[key];
    return undefined;
  }

  function reactorKindLabel(kind) {
    return ({ anaerobic: "厌氧池", anoxic: "缺氧池", aerobic: "好氧池", reactor: "反应池" })[kind] || "反应池";
  }

  function buildKnowledgeGraphModel() {
    state.graphDetails = {};
    const nodes = [];
    const edges = [];
    const nodeMap = new Map();
    const edgeSet = new Set();
    const plant = getPlant();
    const topology = isTopologyModel(state.model) ? getTopology() : null;
    const model = state.model || "asm2d";
    const isSludgeModel = model === "adm1" || model === "sludge-line";
    const exp = state.exp;
    const eff = exp && exp.result ? effluentOf(exp.result) : {};
    const hasEff = Boolean(exp && exp.result);

    const addNode = (id, label, category, detail = {}, extra = {}) => {
      if (!id || nodeMap.has(id)) return null;
      const classes = [`cat-${category}`];
      if (extra.hub) classes.push("hub");
      if (extra.kpi) classes.push("kpi");
      const node = {
        data: {
          id,
          label: `${label}${extra.sub ? `\n${extra.sub}` : ""}`,
          short: label,
          sub: extra.sub || "",
          category,
          search: `${label} ${extra.sub || ""} ${detail.title || ""} ${detail.detail || ""}`.toLowerCase(),
        },
        classes: classes.join(" "),
        position: { x: 0, y: 0 },
      };
      nodeMap.set(id, node);
      nodes.push(node);
      state.graphDetails[id] = {
        id,
        category,
        title: detail.title || label,
        subtitle: detail.subtitle || extra.sub || "",
        detail: detail.detail || "",
        live: detail.live || [],
        note: detail.note || "",
        actions: detail.actions || [],
      };
      return id;
    };
    const addEdge = (from, to, label = "", extra = {}) => {
      if (!from || !to || from === to || !nodeMap.has(from) || !nodeMap.has(to)) return;
      const key = `${from}->${to}`;
      if (edgeSet.has(key)) return;
      edgeSet.add(key);
      edges.push({ data: { id: `e-${edges.length + 1}`, source: from, target: to, label }, classes: extra.classes || "" });
    };
    const updateNodeMeta = (id, label, sub) => {
      const node = nodeMap.get(id);
      if (!node) return;
      node.data.label = `${label}${sub ? `\n${sub}` : ""}`;
      node.data.short = label;
      node.data.sub = sub || "";
      node.data.search = `${label} ${sub || ""} ${state.graphDetails[id]?.detail || ""}`.toLowerCase();
      const detail = state.graphDetails[id];
      if (detail) detail.subtitle = detail.subtitle || sub || "";
    };

    let processIds = [];
    let reactorNodes = [];
    let anaerobicIds = [];
    let anoxicIds = [];
    let aerobicIds = [];
    let clarifierId = null;
    let influentId = null;
    let effluentId = null;

    // 1) 工艺链：优先使用当前 ASM 配置；ASM1 使用工艺拓扑；无配置时展示 A²O 参考原理链。
    if (topology && Array.isArray(topology.units) && topology.units.length) {
      const unitNode = new Map();
      topology.units.forEach((unit, index) => {
        const type = topologyType(unit);
        if (type === "waste") return;
        const id = `u-${unit.id}`;
        unitNode.set(unit.id, id);
        const label = unit.name || topologyTypeLabel(type) || `单元 ${index + 1}`;
        const kindText = topologyTypeLabel(type);
        const detail = {
          title: label,
          subtitle: `拓扑 · ${kindText}`,
          detail: type === "reactor" || ["aerobic", "anoxic", "anaerobic"].includes(type)
            ? (GRAPH_REACTOR_PRINCIPLE[type] || "反应池：按当前拓扑连接与池容参与生化反应。")
            : type === "influent" ? "进水边界：提供流量与水质负荷，是整厂物料平衡的起点。"
            : type === "clarifier" ? "二沉池：泥水重力分离，控制污泥回流 RAS 与剩余污泥排放，稳定出水 SS。"
            : type === "effluent" ? "出水边界：最终排放/回用指标，按 GB18918 一级 A 等标准评估。"
            : "按当前工艺拓扑参与水流与物料输运。",
          live: [
            ["拓扑类型", kindText],
            ["单元 ID", unit.id || "—"],
            ["池容", graphMetric(unit.volume_m3, " m³", 0)],
            ["KLa / 设定", graphMetric(unit.kla_h, " h⁻¹", 0)],
          ].filter((row) => row[1] !== "—" || row[0] === "拓扑类型" || row[0] === "单元 ID"),
          actions: [{ label: "在工艺编排中定位", kind: "bridge", value: { type: "unit", id: unit.id }, tab: "topology" }],
        };
        addNode(id, label, "process", detail, { sub: kindText });
        processIds.push(id);
        if (type === "influent") influentId = id;
        else if (type === "clarifier") clarifierId = id;
        else if (type === "effluent") effluentId = id;
        else if (["aerobic", "anoxic", "anaerobic", "reactor"].includes(type)) {
          reactorNodes.push(id);
          if (type === "anaerobic") anaerobicIds.push(id);
          else if (type === "anoxic") anoxicIds.push(id);
          else if (type === "aerobic") aerobicIds.push(id);
          else aerobicIds.push(id);
        }
      });
      (topology.connections || []).forEach((conn) => {
        const from = unitNode.get(conn.from);
        const to = unitNode.get(conn.to);
        if (!from || !to) return;
        addEdge(from, to, conn.recycle && conn.recycle !== "none" ? "回流" : "水流");
      });
      // 若拓扑没有显式边，则按 units 顺序补一条主水流链，避免图谱看起来断链。
      if (!edges.length) {
        for (let i = 0; i < processIds.length - 1; i += 1) addEdge(processIds[i], processIds[i + 1], "水流");
      }
    } else if (plant && Array.isArray(plant.reactors) && plant.reactors.length) {
      const feed = plant.influent || {};
      influentId = "influent";
      addNode(influentId, "进水", "process", {
        title: "进水边界",
        subtitle: "厂区进水 · 流量/负荷入口",
        detail: "进水边界提供流量与污染物负荷，是整厂物料平衡与出水达标评估的起点。",
        live: [
          ["进水流量", graphMetric(feed.flow_m3_h, " m³/h", 0)],
          ["COD", graphMetric(graphPick(feed, ["cod", "cod_mg_l"]), " mg/L", 1)],
          ["NH4-N", graphMetric(graphPick(feed, ["nh4_n", "nh4_n_mg_l", "nh4"]), " mg/L", 1)],
          ["TN", graphMetric(graphPick(feed, ["tn", "tn_mg_l"]), " mg/L", 1)],
        ],
        actions: [{ label: "定位进水单元", kind: "bridge", value: { type: "influent" }, tab: "topology" }],
      }, { sub: `Q ${graphMetric(feed.flow_m3_h, " m³/h", 0)}` });
      processIds.push(influentId);

      plant.reactors.forEach((reactor, index) => {
        const id = `r-${index}`;
        const kind = reactor.kind || reactor.type || "reactor";
        const kindText = reactorKindLabel(kind);
        const label = reactor.name || `${kindText} ${index + 1}`;
        const doValue = graphPick(reactor, ["do_setpoint", "do", "do_mg_l"]);
        const klaValue = graphPick(reactor, ["kla_h", "kla"]);
        addNode(id, label, "process", {
          title: label,
          subtitle: `${kindText} · ${graphMetric(reactor.volume_m3, " m³", 0)}`,
          detail: GRAPH_REACTOR_PRINCIPLE[kind] || "反应池：按当前池型与曝气/回流设定参与生化反应。",
          live: [
            ["池型", kindText],
            ["池容", graphMetric(reactor.volume_m3, " m³", 0)],
            ["DO 设定", graphMetric(doValue, " mg/L", 1)],
            ["KLa", graphMetric(klaValue, " h⁻¹", 0)],
            ["温度", graphMetric(reactor.temperature_c, " °C", 1)],
          ],
          actions: [{ label: "在工艺编排中定位", kind: "bridge", value: { type: "reactor", index }, tab: "topology" }],
        }, { sub: `${kindText} · DO ${graphMetric(doValue, "", 1)}` });
        processIds.push(id);
        reactorNodes.push(id);
        if (kind === "anaerobic") anaerobicIds.push(id);
        else if (kind === "anoxic") anoxicIds.push(id);
        else if (kind === "aerobic") aerobicIds.push(id);
        else aerobicIds.push(id);
      });

      for (let i = 0; i < processIds.length - 1; i += 1) addEdge(processIds[i], processIds[i + 1], "水流");
      // 内回流（如配置了多级回流）
      let lastProcessId = processIds[processIds.length - 1];
      if (plant.clarifier) {
        clarifierId = "clarifier";
        const c = plant.clarifier || {};
        addNode(clarifierId, "二沉池", "process", {
          title: "二沉池",
          subtitle: "泥水分离 · RAS / WAS",
          detail: "二沉池通过重力沉降实现泥水分离；污泥回流（RAS）维持生化池污泥浓度，剩余污泥（WAS）排出系统。",
          live: [
            ["面积", graphMetric(c.area_m2, " m²", 0)],
            ["池深", graphMetric(c.depth_m, " m", 1)],
            ["RAS 流量", graphMetric(graphPick(c, ["ras_flow_m3_h", "ras_flow"]), " m³/h", 0)],
            ["WAS 流量", graphMetric(graphPick(c, ["was_flow_m3_h", "was_flow"]), " m³/h", 2)],
          ],
          actions: [{ label: "定位二沉池", kind: "bridge", value: { type: "clarifier" }, tab: "topology" }],
        }, { sub: "泥水分离" });
        addEdge(lastProcessId, clarifierId, "水流");
        processIds.push(clarifierId);
        lastProcessId = clarifierId;
        if (reactorNodes.length) addEdge(clarifierId, reactorNodes[0], "污泥回流");
      }
      if (plant.tertiary) {
        addNode("tertiary", "三级过滤", "process", {
          title: "三级过滤",
          subtitle: "深度处理",
          detail: "三级过滤进一步去除悬浮物与残余磷，保障最终出水 SS / TP 稳定达标。",
          actions: [{ label: "定位出水边界", kind: "bridge", value: { type: "effluent" }, tab: "topology" }],
        }, { sub: "深度处理" });
        addEdge(lastProcessId, "tertiary", "水流");
        lastProcessId = "tertiary";
        processIds.push("tertiary");
      }
      effluentId = "effluent";
      addNode(effluentId, "出水", "process", {
        title: "最终出水",
        subtitle: hasEff ? "当前实验已有出水结果" : "尚无运行结果",
        detail: "出水边界汇总当前实验结果；未运行实验时只展示指标定义与标准限值，不展示伪造数值。",
        live: [
          ["COD", `${graphMetric(eff.cod, " mg/L", 1)} / 限值 50`],
          ["NH4-N", `${graphMetric(eff.nh4_n, " mg/L", 2)} / 限值 5`],
          ["TN", `${graphMetric(eff.tn, " mg/L", 2)} / 限值 15`],
          ["TP", `${graphMetric(eff.tp, " mg/L", 2)} / 限值 0.5`],
          ["SS", `${graphMetric(eff.ss, " mg/L", 1)} / 限值 10`],
        ],
        note: hasEff ? "模拟结果" : "等待运行实验",
        actions: [{ label: hasEff ? "打开实验结果" : "去运行实验", kind: "tab", value: hasEff ? "results" : "run" }],
      }, { sub: hasEff ? "当前实验结果" : "排放 / 回用边界" });
      addEdge(lastProcessId, effluentId, "水流");
      processIds.push(effluentId);

      // ADM1 污泥线闭环节点
      if (model === "asm2d-adm1-loop") {
        addNode("digester", "ADM1 消化器", "process", {
          title: "ADM1 厌氧消化器",
          subtitle: "污泥线闭环",
          detail: "厌氧消化将剩余污泥转化为沼气与稳定化泥质，消化液回流至水线补充碳源/氮磷；与 ASM2d 水线耦合形成全厂闭环。",
          actions: [{ label: "查看当前模型配置", kind: "bridge", value: { type: "effluent" }, tab: "topology" }],
        }, { sub: "污泥线闭环" });
        addEdge(clarifierId || lastProcessId, "digester", "剩余污泥");
        addEdge("digester", reactorNodes[0] || influentId, "消化液回流");
        processIds.push("digester");
      }
      const internal = Array.isArray(plant.internal_recycles) ? plant.internal_recycles : [];
      internal.forEach((loop) => {
        const fromIndex = Number(loop.from ?? loop.from_reactor);
        const toIndex = Number(loop.to ?? loop.to_reactor);
        const from = nodeMap.has(`r-${fromIndex}`) ? `r-${fromIndex}` : null;
        const to = nodeMap.has(`r-${toIndex}`) ? `r-${toIndex}` : null;
        if (from && to) addEdge(from, to, "内回流");
      });
    } else if (isSludgeModel) {
      const sludgeChain = model === "adm1"
        ? [["influent", "进料", "进料边界"], ["adm1", "ADM1 消化器", "厌氧消化"], ["biogas", "沼气", "沼气产出"], ["outlet", "消化液", "出料边界"]]
        : [["thickener", "浓缩池", "污泥浓缩"], ["digester", "ADM1 消化器", "厌氧消化"], ["dewater", "脱水机房", "机械脱水"], ["cake", "泥饼", "最终处置"]];
      sludgeChain.forEach(([id, label, sub], idx) => {
        addNode(id, label, "process", {
          title: label,
          subtitle: sub,
          detail: "污泥线工艺单元：按当前污泥线模型配置参与物料与能量平衡计算。",
          actions: [{ label: "在工艺编排中查看", kind: "bridge", value: { type: "influent" }, tab: "topology" }],
        }, { sub });
        processIds.push(id);
        if (idx > 0) addEdge(sludgeChain[idx - 1][0], id, "泥流");
      });
      influentId = sludgeChain[0][0];
      effluentId = sludgeChain[sludgeChain.length - 1][0];
    } else {
      // 无配置时：A²O 参考原理链（明确标注为参考预设，不冒充实时运行数据）
      const fallback = [
        ["influent", "进水", "参考边界", "进水边界：提供流量与污染物负荷。"],
        ["r-0", "厌氧池", "厌氧释磷", GRAPH_REACTOR_PRINCIPLE.anaerobic],
        ["r-1", "缺氧池", "反硝化脱氮", GRAPH_REACTOR_PRINCIPLE.anoxic],
        ["r-2", "好氧池 1", "硝化 / 吸磷", GRAPH_REACTOR_PRINCIPLE.aerobic],
        ["r-3", "好氧池 2", "硝化 / 吸磷", GRAPH_REACTOR_PRINCIPLE.aerobic],
        ["r-4", "好氧池 3", "硝化 / 吸磷", GRAPH_REACTOR_PRINCIPLE.aerobic],
        ["clarifier", "二沉池", "泥水分离", "二沉池：重力沉降分离泥水，控制 RAS 回流与剩余污泥排放。"],
        ["effluent", "出水", "排放 / 回用", "出水边界：按标准限值评估 COD / NH4-N / TN / TP / SS。"],
      ];
      fallback.forEach(([id, label, sub, detail], idx) => {
        addNode(id, label, "process", {
          title: label, subtitle: `${sub} · 参考预设`, detail,
          actions: [{ label: "载入预设并查看工艺", kind: "tab", value: "run" }],
        }, { sub });
        processIds.push(id);
        if (idx > 0) addEdge(fallback[idx - 1][0], id, "水流");
        if (id === "influent") influentId = id;
        else if (id === "clarifier") clarifierId = id;
        else if (id === "effluent") effluentId = id;
        else if (id === "r-1") anoxicIds.push(id);
        else if (id === "r-2" || id === "r-3" || id === "r-4") aerobicIds.push(id);
        else if (id === "r-0") anaerobicIds.push(id);
        if (id.startsWith("r-")) reactorNodes.push(id);
      });
      addEdge("clarifier", "r-0", "污泥回流");
    }

    // 2) 控制节点
    const firstAerobicSel = (() => {
      if (isTopologyModel(model) && aerobicIds.length) {
        const raw = aerobicIds[0].replace(/^u-/, "");
        return { type: "unit", id: raw };
      }
      const idx = reactorNodes.findIndex((id) => aerobicIds.includes(id));
      return idx >= 0 ? { type: "reactor", index: idx } : null;
    })();
    if (aerobicIds.length) {
      const reactorData = [];
      if (Array.isArray(plant?.reactors)) {
        plant.reactors.forEach((r, i) => {
          if (aerobicIds.includes(`r-${i}`)) reactorData.push(r);
        });
      }
      const avgKla = reactorData.length ? reactorData.reduce((sum, r) => sum + (Number(graphPick(r, ["kla_h", "kla"])) || 0), 0) / reactorData.length : null;
      const avgDo = reactorData.length ? reactorData.reduce((sum, r) => sum + (Number(graphPick(r, ["do_setpoint", "do"])) || 0), 0) / reactorData.length : null;
      addNode("ctl-aeration", "曝气 KLa", "control", {
        title: "曝气控制（KLa）",
        subtitle: `${aerobicIds.length} 个好氧单元`,
        detail: "曝气是二级生化工艺最大的能耗项之一。提高 KLa 可提升 DO 与硝化速率，但过曝气会浪费能耗并可能影响反硝化碳源；AI 会在安全包络内寻优。",
        live: [
          ["好氧单元数", `${aerobicIds.length}`],
          ["平均 KLa", graphMetric(avgKla, " h⁻¹", 0)],
          ["平均 DO 设定", graphMetric(avgDo, " mg/L", 1)],
        ],
        actions: firstAerobicSel ? [{ label: "定位首个好氧池", kind: "bridge", value: firstAerobicSel, tab: "topology" }] : [],
      }, { sub: `DO ${graphMetric(avgDo, "", 1)} · KLa ${graphMetric(avgKla, "", 0)}` });
      aerobicIds.forEach((id) => addEdge("ctl-aeration", id, "供氧"));
    }
    const hasPac = model !== "adm1" && model !== "sludge-line" && model !== "asm1";
    if (hasPac) {
      const pacDose = graphPick(plant, ["pac_dose_mg_l", "pac"]) ?? graphPick(plant?.pac || {}, ["dose_mg_l", "dose"]);
      addNode("ctl-pac", "PAC 投加", "control", {
        title: "PAC 化学除磷",
        subtitle: "药剂投加控制",
        detail: "聚合氯化铝（PAC）通过化学沉淀去除残余磷；投加量需与生物除磷、出水 TP 限值及药耗成本平衡。",
        live: [["当前投加量", graphMetric(pacDose, " mg/L", 2)]],
        note: "投加量来自当前工艺配置；未配置时显示 —。",
        actions: [{ label: "查看工艺参数", kind: "tab", value: "topology" }],
      }, { sub: pacDose !== undefined ? `${graphMetric(pacDose, " mg/L", 2)}` : "除磷药剂" });
      if (effluentId) addEdge("ctl-pac", effluentId, "化学除磷");
    }

    // 3) 出水 KPI 节点（真实结果 / 标准限值）
    const kpiDefs = isSludgeModel
      ? [
          { id: "kpi-cod", label: "COD", key: "cod", limit: 50, unit: "mg/L", digits: 1, principle: "化学需氧量：衡量有机污染物总量，是出水达标的核心指标。" },
          { id: "kpi-ss", label: "SS", key: "ss", limit: 10, unit: "mg/L", digits: 1, principle: "悬浮固体：反映泥水分离效果，二沉池与过滤单元直接相关。" },
        ]
      : [
          { id: "kpi-cod", label: "COD", key: "cod", limit: 50, unit: "mg/L", digits: 1, principle: "化学需氧量：衡量有机污染物总量，是出水达标的核心指标。" },
          { id: "kpi-nh4", label: "NH4-N", key: "nh4_n", limit: 5, unit: "mg/L", digits: 2, principle: "氨氮：好氧硝化效果的直接体现，受 DO、泥龄、温度与 KLa 影响。" },
          { id: "kpi-tn", label: "TN", key: "tn", limit: 15, unit: "mg/L", digits: 2, principle: "总氮：缺氧反硝化与好氧硝化的综合结果，受内回流与碳源影响。" },
          ...(model === "asm1" ? [] : [{ id: "kpi-tp", label: "TP", key: "tp", limit: 0.5, unit: "mg/L", digits: 2, principle: "总磷：生物除磷（厌氧释磷/好氧吸磷）与 PAC 化学除磷共同决定。" }]),
          { id: "kpi-ss", label: "SS", key: "ss", limit: 10, unit: "mg/L", digits: 1, principle: "悬浮固体：二沉池泥水分离效果的直接指标，影响出水浊度。" },
        ];
    kpiDefs.forEach((def, idx) => {
      const value = hasEff ? Number(eff[def.key]) : null;
      const valid = value !== null && Number.isFinite(value);
      const status = !hasEff ? "等待实验" : (valid ? (value <= def.limit ? "达标" : "超限") : "无结果");
      addNode(def.id, def.label, "control", {
        title: `${def.label} 出水指标`,
        subtitle: `GB18918 一级 A · 限值 ${def.limit} ${def.unit}`,
        detail: def.principle,
        live: [
          ["当前值", hasEff ? graphMetric(value, ` ${def.unit}`, def.digits) : "—"],
          ["限值", `${def.limit} ${def.unit}`],
          ["状态", status],
        ],
        note: hasEff ? "来自当前实验结果" : "未运行实验时仅展示指标定义与限值，不填伪造值。",
        actions: [{ label: hasEff ? "打开实验结果" : "去运行实验", kind: "tab", value: hasEff ? "results" : "run" }],
      }, { sub: `${hasEff ? graphMetric(value, "", def.digits) : "—"} / ${def.limit}`, kpi: true });
      if (effluentId) addEdge(effluentId, def.id, "出水");
    });

    // 4) AI 八阶段闭环 + 复盘知识库
    const aiDetail = state.aiDetail && state.aiDetail.id === state.aiCycleId ? state.aiDetail : null;
    const latestCycleNo = Number(aiDetail?.cycles_completed) || 0;
    const steps = Array.isArray(aiDetail?.steps) ? aiDetail.steps : [];
    const stageStatus = {};
    steps.forEach((step) => {
      const key = step.stage || step.phase || step.name || "";
      if (!key) return;
      const cycle = Number(step.cycle_no ?? step.cycle ?? 0);
      if (cycle && latestCycleNo && cycle !== latestCycleNo) return;
      stageStatus[key] = step.status || step.decision || "已记录";
    });
    GRAPH_AI_STAGES.forEach(([key, label, duty], idx) => {
      const id = `ai-${key}`;
      const status = stageStatus[key] || "待运行";
      addNode(id, label, "ai", {
        title: label,
        subtitle: "AI 闭环八阶段",
        detail: duty,
        live: [
          ["当前状态", aiDetail ? status : "暂无运行记录"],
          ["最近闭环", aiDetail ? (aiDetail.name || aiDetail.id || "—") : "尚未加载"],
          ["周期", aiDetail ? `${latestCycleNo}/${Number(aiDetail.cycles_requested) || 0}` : "—"],
        ],
        note: "阶段状态来自最近一次 AI 闭环记录；无记录时不代表已执行。",
        actions: [
          { label: aiDetail ? "去闭环回放" : "去启动 AI 闭环", kind: aiDetail ? "ai-replay" : "ai-sub", value: aiDetail ? aiDetail.id : "plan" },
        ],
      }, { sub: aiDetail ? status : "待运行" });
      if (idx > 0) addEdge(`ai-${GRAPH_AI_STAGES[idx - 1][0]}`, id, "");
    });
    if (effluentId) addEdge(effluentId, "ai-observe", "工况数据");

    const entries = Array.isArray(state.graphKnowledge) ? state.graphKnowledge.slice(0, 7) : [];
    const strategies = Array.isArray(state.graphStrategies) ? state.graphStrategies.filter((s) => s && (s.status === "accepted" || s.status === "proposed")).slice(0, 4) : [];
    addNode("kb", "复盘知识库", "knowledge", {
      title: "复盘知识库",
      subtitle: `${entries.length} 条知识 · ${strategies.length} 条策略`,
      detail: "自动实验与 AI 闭环复盘沉淀的可复用经验（参数组合、情景应对、标定结论等）；知识条目会按关键词关联到工艺单元、控制策略和出水 KPI。",
      live: [
        ["知识条目", `${entries.length}`],
        ["策略候选", `${strategies.length}`],
        ["来源", "自动实验 / AI 复盘 / 历史归集"],
      ],
      note: entries.length ? "点击下方知识节点查看摘要。" : "知识库暂无条目：去「优化与自动实验」运行或归集历史记录后，这里会自动出现可关联的知识。",
      actions: [{ label: "去优化与自动实验", kind: "ai-sub", value: "lab" }, { label: "刷新图谱", kind: "refresh-graph" }],
    }, { sub: `${entries.length} 知识 · ${strategies.length} 策略`, hub: true });
    addEdge("ai-review", "kb", "沉淀");

    const keywordTargets = [
      { re: /曝气|kla|溶解氧|\bdo\b|风机/i, ids: ["ctl-aeration", ...aerobicIds].filter(Boolean) },
      { re: /氨氮|nh4|硝化/i, ids: ["kpi-nh4", ...aerobicIds.slice(0, 1)].filter(Boolean) },
      { re: /总氮|\btn\b|反硝化|缺氧/i, ids: ["kpi-tn", ...anoxicIds.slice(0, 1)].filter(Boolean) },
      { re: /除磷|总磷|\btp\b|pac|药/i, ids: ["ctl-pac", "kpi-tp"].filter((id) => nodeMap.has(id)) },
      { re: /回流|ras|二沉|沉降|污泥/i, ids: [clarifierId, "kpi-ss"].filter((id) => id && nodeMap.has(id)) },
      { re: /cod|有机物|负荷/i, ids: ["kpi-cod"].filter((id) => nodeMap.has(id)) },
    ];
    entries.forEach((entry, idx) => {
      const id = `k-${idx}`;
      const title = String(entry.title || `知识条目 ${idx + 1}`);
      const summary = String(entry.summary || entry.detail || "");
      const kind = String(entry.kind || "knowledge");
      const text = `${title} ${summary} ${String(entry.tags || "")}`;
      addNode(id, graphShort(title, 16), "knowledge", {
        title,
        subtitle: `知识条目 · ${kind}`,
        detail: summary || "该知识条目暂无摘要。",
        live: [
          ["类型", kind],
          ["创建时间", entry.created_at ? new Date(Number(entry.created_at) * 1000).toLocaleString() : "—"],
        ],
        note: entry.id ? `条目 ID：${entry.id}` : "",
        actions: [{ label: "去优化与自动实验", kind: "ai-sub", value: "lab" }],
      });
      addEdge("kb", id, "");
      for (const rule of keywordTargets) {
        if (rule.re.test(text) && rule.ids.length) {
          addEdge(id, rule.ids[0], "关联");
          break;
        }
      }
    });
    strategies.forEach((strategy, idx) => {
      const id = `st-${idx}`;
      const title = String(strategy.name || `策略候选 ${idx + 1}`);
      const status = String(strategy.status || "—");
      addNode(id, graphShort(`策略·${title}`, 16), "knowledge", {
        title: `策略候选：${title}`,
        subtitle: `状态：${status} · 仿真候选`,
        detail: "自动实验产出的控制策略候选；需人工审批与回归门通过后才允许进入生产，绝不自动替换生产参数。",
        live: [
          ["状态", status],
          ["来源运行", strategy.source_run_id || "—"],
          ["仅仿真", strategy.simulation_only ? "是" : "—"],
          ["现场写入", strategy.field_write ? "是" : "否"],
        ],
        actions: [{ label: "去优化与自动实验", kind: "ai-sub", value: "lab" }],
      });
      addEdge("kb", id, "");
    });

    // 5) 确定性坐标布局：工艺链横排，控制在上，KPI 在右，AI 在下，知识库最下方。
    const processCount = processIds.length || 1;
    processIds.forEach((id, idx) => {
      const node = nodeMap.get(id);
      if (node) node.position = { x: idx * 120, y: 0 };
    });
    let maxProcessX = (processCount - 1) * 120;
    if (nodeMap.has("ctl-aeration")) {
      const targets = aerobicIds.map((id) => nodeMap.get(id)).filter(Boolean);
      const avgX = targets.length ? targets.reduce((sum, n) => sum + n.position.x, 0) / targets.length : 0;
      nodeMap.get("ctl-aeration").position = { x: avgX, y: -128 };
    }
    if (nodeMap.has("ctl-pac")) {
      const anchor = effluentId && nodeMap.has(effluentId) ? nodeMap.get(effluentId) : nodeMap.get(processIds[processIds.length - 1]);
      nodeMap.get("ctl-pac").position = { x: (anchor?.position.x || maxProcessX) + 16, y: 128 };
    }
    const kpiNodes = kpiDefs.filter((def) => nodeMap.has(def.id));
    kpiNodes.forEach((def, idx) => {
      nodeMap.get(def.id).position = { x: maxProcessX + 138, y: -116 + idx * 60 };
    });
    // AI 八阶段排在工艺链下方
    GRAPH_AI_STAGES.forEach(([key], idx) => {
      const node = nodeMap.get(`ai-${key}`);
      if (node) node.position = { x: idx * 98, y: 224 };
    });
    const aiEndX = (GRAPH_AI_STAGES.length - 1) * 98;
    const kbNode = nodeMap.get("kb");
    if (kbNode) kbNode.position = { x: Math.max(maxProcessX, aiEndX) + 130, y: 224 };
    // 知识条目与策略候选排在最下方（每行 4 条，保证文字可读）
    const rowY = 326;
    entries.forEach((_, idx) => {
      const node = nodeMap.get(`k-${idx}`);
      if (node) node.position = { x: (idx % 4) * 118, y: rowY + Math.floor(idx / 4) * 60 };
    });
    const strategyY = rowY + Math.ceil(entries.length / 4) * 60 + (entries.length ? 16 : 0);
    strategies.forEach((_, idx) => {
      const node = nodeMap.get(`st-${idx}`);
      if (node) node.position = { x: (idx % 4) * 118, y: strategyY + Math.floor(idx / 4) * 60 };
    });

    return { nodes, edges, entries, strategies, processCount };
  }

  function graphStatusText(exp) {
    if (!exp) return "";
    return statusLabel(exp.status);
  }

  function ensureGraphStyle() {
    return [
      {
        selector: "node",
        style: {
          "shape": "round-rectangle",
          "width": 104,
          "height": 40,
          "background-color": "#ffffff",
          "border-width": 2,
          "border-color": "#9bb3bd",
          "label": "data(label)",
          "font-family": "IBM Plex Sans, Noto Sans SC, PingFang SC, sans-serif",
          "font-size": 12.5,
          "font-weight": 600,
          "color": "#14323d",
          "text-wrap": "wrap",
          "text-max-width": 94,
          "text-valign": "center",
          "text-halign": "center",
          "line-height": 1.22,
          "text-overflow-wrap": "anywhere",
        },
      },
      { selector: "node.cat-process", style: { "background-color": "#e7f7f3", "border-color": "#0f766e", "color": "#0f3f3b" } },
      { selector: "node.cat-control", style: { "background-color": "#e8f2ff", "border-color": "#2563eb", "color": "#16376b" } },
      { selector: "node.cat-control.kpi", style: { "width": 80, "height": 40, "background-color": "#fff7e6", "border-color": "#c5720b", "color": "#5c3b08", "text-max-width": 72 } },
      { selector: "node.cat-ai", style: { "width": 84, "height": 38, "background-color": "#f1ecff", "border-color": "#7c5cd6", "color": "#3e2b79", "font-size": 11.5, "text-max-width": 74 } },
      { selector: "node.cat-knowledge", style: { "height": 36, "background-color": "#eef7ea", "border-color": "#3f8a4c", "color": "#244c2d", "font-size": 11.5, "text-max-width": 92 } },
      { selector: "node.hub", style: { "width": 118, "height": 46, "background-color": "#0f766e", "border-color": "#0a5a55", "color": "#ffffff", "font-size": 12.5, "font-weight": 700, "text-max-width": 104 } },
      {
        selector: "edge",
        style: {
          "curve-style": "bezier",
          "line-color": "#7f9fad",
          "target-arrow-color": "#638898",
          "target-arrow-shape": "triangle",
          "arrow-scale": 0.85,
          "width": 1.8,
          "label": "data(label)",
          "font-size": 9.5,
          "font-family": "IBM Plex Sans, Noto Sans SC, PingFang SC, sans-serif",
          "color": "#3d5b67",
          "text-rotation": "none",
          "text-background-color": "#ffffff",
          "text-background-opacity": 0.9,
          "text-background-padding": 2,
          "text-margin-y": -5,
        },
      },
      { selector: "node.dimmed", style: { "opacity": 0.14 } },
      { selector: "edge.dimmed", style: { "opacity": 0.08 } },
      { selector: "node.hit", style: { "border-width": 4, "border-color": "#d97706" } },
      { selector: "node:selected", style: { "border-width": 4, "border-color": "#d97706" } },
      { selector: "node:active", style: { "overlay-opacity": 0.08 } },
    ];
  }

  function graphElementPayload(model) {
    return [
      ...model.nodes.map((node) => ({ group: "nodes", data: node.data, classes: node.classes, position: node.position })),
      ...model.edges.map((edge) => ({ group: "edges", data: edge.data, classes: edge.classes })),
    ];
  }

  function renderKnowledgeGraph() {
    const container = $("#knowledge-graph");
    if (!container || !window.cytoscape) return;
    const model = buildKnowledgeGraphModel();
    state.graphData = model;
    const payload = graphElementPayload(model);
    if (!state.graphCy) {
      state.graphCy = window.cytoscape({
        container,
        elements: payload,
        style: ensureGraphStyle(),
        layout: { name: "preset", fit: true, padding: 32 },
        minZoom: 0.16,
        maxZoom: 2.4,
        pixelRatio: "auto",
      });
      state.graphCy.on("tap", "node", (event) => {
        const id = event.target.id();
        selectGraphNode(id);
      });
      state.graphCy.on("tap", (event) => {
        if (event.target === state.graphCy) {
          state.graphCy.elements().unselect();
          renderGraphDetail(null);
        }
      });
      if (window.ResizeObserver) {
        state.graphResizeObserver?.disconnect?.();
        state.graphResizeObserver = new ResizeObserver(() => {
          if (state.graphCy && state.tab === "ai" && state.aiSub === "graph") {
            state.graphCy.resize();
          }
        });
        state.graphResizeObserver.observe(container);
      }
    } else {
      state.graphCy.elements().remove();
      state.graphCy.add(payload);
      state.graphCy.layout({ name: "preset", fit: true, padding: 32 }).run();
    }
    state.graphCy.resize();
    applyGraphView({ fit: true });
    const stats = $("#graph-stats");
    if (stats) {
      const knowledgeCount = model.entries.length + model.strategies.length;
      stats.innerHTML = `<span><b>${model.nodes.length}</b> 节点</span><span><b>${model.edges.length}</b> 关系</span><span><b>${knowledgeCount}</b> 知识/策略</span>`;
    }
    const meta = $("#ai-sub-meta-graph");
    if (meta) meta.textContent = `${model.nodes.length} 节点 · ${model.entries.length} 知识`;
    const nodeSelect = $("#graph-node-select");
    if (nodeSelect) {
      const groups = [
        ["工艺单元", "process"],
        ["控制与 KPI", "control"],
        ["AI 闭环", "ai"],
        ["知识与策略", "knowledge"],
      ];
      nodeSelect.innerHTML = `<option value="">快速定位节点…</option>` + groups.map(([label, cat]) => {
        const opts = model.nodes.filter((n) => n.data.category === cat).map((n) => `<option value="${esc(n.data.id)}">${esc(n.data.short || n.data.label)}</option>`).join("");
        return opts ? `<optgroup label="${label}">${opts}</optgroup>` : "";
      }).join("");
      nodeSelect.value = state.graphSelected && state.graphDetails[state.graphSelected] ? state.graphSelected : "";
    }
    const note = $("#graph-note");
    if (note) {
      const modelLabel = { "asm2d": "ASM2d 整厂", "asm2d-parallel": "ASM2d 多系列", "asm2d-adm1-loop": "ASM2d + ADM1 闭环", "asm1": "ASM1 拓扑", "adm1": "ADM1 污泥线", "sludge-line": "污泥线" }[state.model] || state.model || "当前模型";
      const err = state.graphFetchError ? ` · ${state.graphFetchError}` : "";
      const mobileHint = window.matchMedia && window.matchMedia("(max-width: 640px)").matches ? "移动端可先用「快速定位节点」或双指放大；" : "";
      state.graphBaseNote = `数据源：${modelLabel} 当前配置 + 真实接口（知识库 / 策略候选）${err}；${mobileHint}点击节点查看职责、当前值与可执行动作。`;
      note.textContent = state.graphBaseNote;
    }
    // 若之前选中节点仍存在则重新选中
    if (state.graphSelected && state.graphDetails[state.graphSelected] && state.graphCy.getElementById(state.graphSelected).length) {
      selectGraphNode(state.graphSelected);
    }
  }

  function applyGraphView(options = {}) {
    const cy = state.graphCy;
    if (!cy) return;
    const filter = state.graphFilter || "all";
    const query = String($("#graph-search")?.value || "").trim().toLowerCase();
    let matched = 0;
    cy.batch(() => {
      cy.nodes().forEach((node) => {
        const cat = node.data("category");
        const catOk = filter === "all" || cat === filter || (filter === "knowledge" && cat === "knowledge");
        const text = String(node.data("search") || node.data("label") || "").toLowerCase();
        const queryOk = !query || text.includes(query);
        const visible = catOk && queryOk;
        node.toggleClass("dimmed", !visible);
        node.toggleClass("hit", Boolean(query) && queryOk);
        if (visible) matched += 1;
      });
      cy.edges().forEach((edge) => {
        edge.toggleClass("dimmed", edge.source().hasClass("dimmed") || edge.target().hasClass("dimmed"));
      });
    });
    const note = $("#graph-note");
    if (note) {
      const base = state.graphBaseNote || note.textContent;
      note.textContent = query ? `${base}；搜索“${query}”匹配 ${matched} 个节点。` : base;
    }
    if (options.fit) {
      const visible = cy.nodes().not(".dimmed");
      if (visible.length) cy.fit(visible, 36);
      else cy.fit(cy.elements(), 36);
    }
  }

  function fitGraph(animate = true) {
    const cy = state.graphCy;
    if (!cy) return;
    const visible = cy.nodes().not(".dimmed");
    if (visible.length) cy.animate({ fit: { eles: visible, padding: 36 } }, { duration: animate ? 240 : 0 });
    else cy.animate({ fit: { eles: cy.elements(), padding: 36 } }, { duration: animate ? 240 : 0 });
  }

  function layoutKnowledgeGraph() {
    const cy = state.graphCy;
    if (!cy) return;
    cy.layout({
      name: "cose",
      animate: true,
      animationDuration: 520,
      fit: true,
      padding: 36,
      randomize: true,
      nodeRepulsion: () => 7200,
      idealEdgeLength: () => 118,
      edgeElasticity: () => 78,
      gravity: 0.35,
    }).run();
    toast("图谱已重新自动排布");
  }

  function exportKnowledgeGraph() {
    const cy = state.graphCy;
    if (!cy) { toast("图谱尚未加载", "warn"); return; }
    try {
      const uri = cy.png({ full: true, scale: 2, bg: "#ffffff" });
      const link = document.createElement("a");
      link.href = uri;
      link.download = `aquapilot-knowledge-graph-${new Date().toISOString().slice(0, 10)}.png`;
      document.body.appendChild(link);
      link.click();
      link.remove();
      toast("图谱 PNG 已导出");
    } catch (error) {
      toast(`导出失败：${error.message || error}`, "error");
    }
  }

  function selectGraphNode(id, options = {}) {
    const cy = state.graphCy;
    if (!cy) return;
    const node = cy.getElementById(id);
    if (!node || !node.length) return;
    state.graphSelected = id;
    cy.elements().unselect();
    node.select();
    const nodeSelect = $("#graph-node-select");
    if (nodeSelect) nodeSelect.value = id;
    if (options.focus || cy.zoom() < 0.55) {
      cy.animate({ center: { eles: node }, zoom: Math.max(0.78, Math.min(1.0, cy.zoom() < 0.55 ? 0.82 : cy.zoom())) }, { duration: 300 });
    }
    renderGraphDetail(state.graphDetails[id]);
  }

  function renderGraphDetail(detail) {
    const el = $("#graph-detail");
    if (!el) return;
    if (!detail) {
      state.graphActions = [];
      el.innerHTML = `<div class="graph-detail-empty"><strong>点击图中任意节点</strong><p>查看节点职责、当前工况值、上下游关系，以及可执行动作（如在工艺编排中定位、切换 AI 分区或回放闭环）。</p><p class="hint">图谱为当前配置与真实接口数据的可视化；无运行记录时只展示工艺原理与 AI 闭环结构，不伪造实时结果。</p></div>`;
      return;
    }
    const catLabel = GRAPH_KIND_LABEL[detail.category] || detail.category;
    const liveRows = (detail.live || []).map(([k, v]) => `<div class="gd-row"><span>${esc(k)}</span><b class="mono">${esc(String(v ?? "—"))}</b></div>`).join("");
    state.graphActions = Array.isArray(detail.actions) ? detail.actions : [];
    el.innerHTML = `
      <div class="gd-head"><span class="gd-badge cat-${esc(detail.category || "process")}">${esc(catLabel)}</span><span class="gd-id mono">${esc(detail.id || "")}</span></div>
      <h4>${esc(detail.title || "节点")}</h4>
      ${detail.subtitle ? `<div class="gd-sub">${esc(detail.subtitle)}</div>` : ""}
      <p class="gd-desc">${esc(detail.detail || "暂无说明")}</p>
      ${liveRows ? `<div class="gd-rows">${liveRows}</div>` : ""}
      ${detail.note ? `<p class="gd-note">${esc(detail.note)}</p>` : ""}
      <div class="gd-actions">${state.graphActions.map((a, i) => `<button class="btn ghost mini" type="button" data-graph-action="${i}">${esc(a.label)}</button>`).join("")}</div>`;
  }

  async function loadKnowledgeGraph(options = {}) {
    if (state.tab !== "ai" && !options.force) return;
    if (!window.cytoscape) {
      const note = $("#graph-note");
      if (note) note.textContent = "图谱库（Cytoscape.js）未加载，当前环境可继续使用其余功能。";
      return;
    }
    const now = Date.now();
    const stale = now - (state.graphFetchedAt || 0) > 15000;
    const seq = ++state.graphSeq;
    if (options.force || stale || !state.graphFetchedAt) {
      const [knowledgeResult, strategyResult] = await Promise.allSettled([
        api("/api/v1/knowledge?limit=40"),
        api("/api/v1/strategies?limit=8"),
      ]);
      if (seq !== state.graphSeq) return;
      let authBlocked = false;
      if (knowledgeResult.status === "fulfilled") {
        state.graphKnowledge = Array.isArray(knowledgeResult.value?.entries) ? knowledgeResult.value.entries : [];
      } else {
        const status = knowledgeResult.reason?.problem?.status;
        if (status === 401 || status === 403) authBlocked = true;
        state.graphKnowledge = Array.isArray(state.graphKnowledge) ? state.graphKnowledge : [];
      }
      if (strategyResult.status === "fulfilled") {
        state.graphStrategies = Array.isArray(strategyResult.value?.strategies) ? strategyResult.value.strategies : [];
      } else {
        state.graphStrategies = Array.isArray(state.graphStrategies) ? state.graphStrategies : [];
      }
      state.graphFetchError = authBlocked ? "登录后可读取知识库与策略候选（工艺与 AI 结构仍可查看）" : "";
      state.graphFetchedAt = now;
    }
    if (state.tab !== "ai" || state.aiSub !== "graph") return;
    const container = $("#knowledge-graph");
    if (container && !container.offsetWidth) {
      requestAnimationFrame(() => { if (state.tab === "ai" && state.aiSub === "graph") { renderKnowledgeGraph(); state.graphCy?.resize(); } });
      return;
    }
    renderKnowledgeGraph();
  }


  // =======================================================================
  // ML 实验室 + 可视化流程编排
  // =======================================================================

  const ML_STATUS_LABELS = {queued: "排队中", running: "训练中", succeeded: "已完成", failed: "失败", archived: "已归档", candidate: "候选", champion: "冠军"};

  function mlJsonParse(raw, fallback) {
    try { return typeof raw === "string" ? JSON.parse(raw) : raw; } catch (_) { return fallback; }
  }
  function mlTime(unix) {
    if (!unix) return "—";
    try { return new Date(Number(unix) * 1000).toLocaleString(); } catch (_) { return String(unix); }
  }
  function mlModelLabel(kind) { return ML_MODEL_LABELS[kind] || kind || "—"; }
  function mlSourceLabel(source) { return ML_SOURCE_LABELS[source] || source || "—"; }
  function mlRoleNote() {
    if (hasRole("operator")) return "";
    return `<p class="ml-role-note">当前为只读/游客视角：可以查看数据集、训练结果、注册表与流程定义；创建数据集、启动训练、保存/运行流程与晋级模型需要操作员账号登录。</p>`;
  }
  function mlColumns(dataset) {
    if (!dataset) return [];
    if (Array.isArray(dataset.columns)) return dataset.columns.map((c) => (typeof c === "string" ? c : c?.name)).filter(Boolean);
    if (dataset.detail?.columns) return dataset.detail.columns;
    return [];
  }
  function mlDefaultTarget(columns) {
    for (const candidate of ["effluent_nh4", "effluent_cod", "nh4_n", "cod", "tn"]) {
      if (columns.includes(candidate)) return candidate;
    }
    return columns[columns.length - 1] || "";
  }
  function mlSuggestFeatures(columns, target) {
    const nonEffluent = columns.filter((c) => !c.startsWith("effluent_") && c !== "time_min" && c !== "minute" && c !== target);
    if (columns.some((c) => c.startsWith("effluent_")) && nonEffluent.length >= 2) return nonEffluent;
    return columns.filter((c) => c !== target && c !== "time_min" && c !== "minute");
  }
  function mlFeatureChecksHtml(columns, target, preferred, prefix) {
    const chosen = new Set(preferred && preferred.length ? preferred : mlSuggestFeatures(columns, target));
    chosen.delete(target);
    const list = columns.filter((c) => c !== target);
    if (!list.length) return `<div class="hint">没有可用特征列</div>`;
    return list.map((c) => `<label><input type="checkbox" data-ml-feature="${esc(c)}" ${chosen.has(c) ? "checked" : ""}><span title="${esc(c)}">${esc(c)}</span></label>`).join("");
  }
  function mlGetCheckedFeatures(container) {
    return $$("input[data-ml-feature]:checked", container).map((input) => input.dataset.mlFeature);
  }
  function mlSetCheckedFeatures(container, features) {
    const set = new Set(features || []);
    $$("input[data-ml-feature]", container).forEach((input) => { input.checked = set.has(input.dataset.mlFeature); });
  }

  // ---------------- overview / KPIs
  function renderMlKpis() {
    const ds = state.mlDatasets.length;
    const runs = state.mlRuns.filter((r) => r.status === "succeeded").length;
    const champions = state.mlRuns.filter((r) => r.stage === "champion").length;
    const wfs = state.workflows.length;
    const set = (id, val) => { const el = $(id); if (el) el.textContent = val; };
    set("#ml-kpi-datasets", String(ds));
    set("#ml-kpi-runs", `${runs}/${state.mlRuns.length}`);
    set("#ml-kpi-champions", String(champions));
    set("#ml-kpi-workflows", String(wfs));
    set("#ml-sub-meta-data", `${ds} 个`);
    set("#ml-sub-meta-train", `${state.mlRuns.length} 条`);
    set("#ml-sub-meta-registry", `${champions} 冠军`);
    set("#ml-sub-meta-flow", `${wfs} 条`);
  }

  function mlDeviceBackendLabel(backend) {
    return backend === "cuda" ? "CUDA GPU" : backend === "metal" ? "Metal GPU" : "CPU";
  }

  function renderMlDevice() {
    const bar = $("#ml-device-bar"), title = $("#ml-device-title"), sub = $("#ml-device-sub"), badge = $("#ml-device-badge");
    const info = state.mlDevice;
    if (!info) {
      if (title) title.textContent = state.mlDeviceBusy ? "正在探测训练设备…" : "训练设备状态未知";
      if (sub) sub.textContent = "读取 CPU 核心数与 GPU / CUDA / Metal 能力…";
      if (badge) { badge.textContent = "探测中"; badge.className = "ml-badge"; }
      mlUpdateTrainDeviceHint();
      return;
    }
    const core = info.cpu_cores ?? "—";
    if (info.gpu_available) {
      bar?.classList.remove("warn"); bar?.classList.add("ok");
      const label = info.auto_backend_label || mlDeviceBackendLabel(info.auto_backend);
      if (title) title.textContent = `GPU 可用 · MLP 将使用 ${label} 加速`;
      if (sub) sub.textContent = `${info.gpu_name || "GPU"} · CPU ${core} 核 · Ridge / 随机森林固定 CPU · 请求不可用时自动降级`;
      if (badge) { badge.textContent = "GPU 可用"; badge.className = "ml-badge good"; }
    } else {
      bar?.classList.remove("ok"); bar?.classList.add("warn");
      if (title) title.textContent = "GPU 不可用 · MLP 已自动降级为 CPU 训练";
      if (sub) sub.textContent = `原因：${info.reason || info.message || "未检测到可用 GPU"} · CPU ${core} 核 · 训练结果会标注 CPU 降级`;
      if (badge) { badge.textContent = "GPU 不可用 · 降级 CPU"; badge.className = "ml-badge warn"; }
    }
    mlUpdateTrainDeviceHint();
  }

  function mlUpdateTrainDeviceHint() {
    const note = $("#ml-train-device-note");
    if (!note) return;
    const info = state.mlDevice;
    const requested = $("#ml-train-device")?.value || "auto";
    if (!info) { note.textContent = "加载设备能力…"; return; }
    if (requested === "cpu") { note.textContent = "已选择仅 CPU：不会尝试 GPU，也不会标记降级。"; return; }
    const label = mlDeviceBackendLabel(requested === "auto" ? info.auto_backend : requested);
    if (info.gpu_available && (requested === "auto" || requested === info.auto_backend)) {
      note.textContent = `当前设备 GPU 可用：MLP 将使用 ${label} 加速；Ridge / 随机森林固定 CPU。`;
    } else if (info.gpu_available) {
      note.textContent = `当前设备可用 ${info.auto_backend_label || mlDeviceBackendLabel(info.auto_backend)}，不支持请求的 ${requested.toUpperCase()}；训练将自动降级为 CPU 并在结果中标注。`;
    } else {
      const why = info.reason || "未检测到可用的 GPU 加速设备";
      note.textContent = requested === "auto"
        ? `当前设备无可用 GPU：${why}；MLP 训练将自动降级为 CPU，并在结果与报告中标注。`
        : `请求 ${requested.toUpperCase()} 不可用：${why}；训练将自动降级为 CPU，并在结果与报告中标注。`;
    }
  }

  async function loadMlDevice() {
    state.mlDeviceBusy = true;
    try {
      const info = await api("/api/v1/ml/device");
      state.mlDevice = info;
      renderMlDevice();
    } finally {
      state.mlDeviceBusy = false;
    }
  }

  async function loadMlTab(options = {}) {
    await Promise.all([
      loadMlDevice().catch(() => {}),
      loadMlDatasets({ quiet: options.quiet }).catch((error) => { if (!options.quiet) toast(error.message, "error"); }),
      loadMlRuns({ quiet: options.quiet }).catch(() => {}),
      loadWorkflows({ quiet: options.quiet }).catch(() => {}),
      loadWorkflowTemplates().catch(() => {}),
    ]);
    renderMlKpis();
    if (state.mlSub === "flow") {
      ensureWorkflowLoaded().catch(() => {});
    }
  }

  // ---------------- ML datasets
  async function loadMlDatasets(options = {}) {
    const payload = await api("/api/v1/ml/datasets?limit=100");
    state.mlDatasets = Array.isArray(payload.items) ? payload.items : [];
    renderMlDatasetList();
    renderMlKpis();
    const count = $("#ml-dataset-count");
    if (count) count.textContent = `${state.mlDatasets.length} 个数据集`;
    populateMlDatasetSelectors();
    if (state.mlDatasets.length && !state.mlDatasetId) {
      const first = state.mlDatasets.find((d) => d.id === state.mlTrainDatasetId) || state.mlDatasets[0];
      await selectMlDataset(first.id, { quiet: options.quiet });
    } else if (state.mlDatasetId && !options.quiet) {
      const exists = state.mlDatasets.some((d) => d.id === state.mlDatasetId);
      if (!exists) { state.mlDatasetId = null; state.mlDatasetDetail = null; renderMlDatasetDetail(); }
    }
    if (!state.mlExperiments.length) loadMlExperiments().catch(() => {});
  }

  async function loadMlExperiments() {
    const payload = await api("/api/v1/experiments?limit=60");
    state.mlExperiments = (payload.items || []).filter((e) => e.status === "succeeded");
    const select = $("#ml-ds-experiment");
    if (select) {
      const current = select.value;
      select.innerHTML = `<option value="">选择一个已完成实验…</option>` + state.mlExperiments.map((e) =>
        `<option value="${esc(e.id)}">${esc(e.name)} · ${esc(e.model || "")} · ${esc(e.id.slice(0, 8))}</option>`).join("");
      if (state.mlExperiments.some((e) => e.id === current)) select.value = current;
    }
  }

  function mlSourceNote(source) {
    return ({
      synthetic_plant: "合成示例：按典型 A2O 响应面生成（含 DO/SRT/温度/MLSS/PAC 非线性），仅用于演示与测试训练流程。",
      uci_public: "UCI 公开污水厂数据集：真实 30 天日尺度（30 行，flow/cod/bod/ss/ph），适合小样本基线或数据体检。",
      experiment: "读取已完成实验的 samples.csv（仿真结果），字段随实验模型。",
      upload: "上传任意数值 CSV：首行表头、至少 2 列，空值按所选目标/特征做完整案例分析。",
    })[source] || "";
  }

  function renderMlDatasetList() {
    const el = $("#ml-dataset-list");
    if (!el) return;
    if (!state.mlDatasets.length) {
      el.innerHTML = `<div class="empty">还没有 ML 数据集<small>右侧新建：可以用合成示例、UCI 公开集、实验 samples.csv 或上传 CSV</small></div>`;
      return;
    }
    el.innerHTML = state.mlDatasets.map((d) => `<button class="queue-item ${d.id === state.mlDatasetId ? "active" : ""}" type="button" data-ml-dataset="${esc(d.id)}">
      <span class="q-top"><span class="q-name" title="${esc(d.name)}">${esc(d.name)}</span><span class="ai-badge">${esc(d.row_count)} 行</span></span>
      <span class="q-sub"><span>${esc(mlSourceLabel(d.source))}</span><span>sha ${esc(String(d.sha256 || "").slice(0, 10))}</span></span>
    </button>`).join("");
  }

  function populateMlDatasetSelectors() {
    const opts = state.mlDatasets.map((d) => `<option value="${esc(d.id)}">${esc(d.name)} · ${esc(d.row_count)} 行 · ${esc(mlSourceLabel(d.source))}</option>`).join("");
    const trainSelect = $("#ml-train-dataset");
    if (trainSelect) {
      const current = state.mlTrainDatasetId || trainSelect.value || state.mlDatasetId || "";
      trainSelect.innerHTML = opts || `<option value="">暂无数据集</option>`;
      if (state.mlDatasets.some((d) => d.id === current)) trainSelect.value = current;
    }
    const wfSelect = $("#wf-run-dataset");
    if (wfSelect) {
      const current = wfSelect.value || state.mlDatasetId || "";
      wfSelect.innerHTML = opts || `<option value="">暂无数据集</option>`;
      if (state.mlDatasets.some((d) => d.id === current)) wfSelect.value = current;
    }
  }

  async function selectMlDataset(id, options = {}) {
    state.mlDatasetId = id;
    state.mlSplitPreview = null;
    renderMlDatasetList();
    const detail = await api(`/api/v1/ml/datasets/${encodeURIComponent(id)}`);
    if (state.mlDatasetId !== id) return;
    state.mlDatasetDetail = detail;
    renderMlDatasetDetail();
    applyDatasetToForms(detail, options);
  }

  function applyDatasetToForms(detail, options = {}) {
    const columns = mlColumns(detail);
    const target = mlDefaultTarget(columns);
    const features = mlSuggestFeatures(columns, target);
    fillMlTargetFeatures("#ml-split-target", "#ml-split-features", columns, target, features);
    fillMlTargetFeatures("#ml-train-target", "#ml-train-features", columns, target, features);
    state.mlTrainDatasetId = detail.id;
    const trainSelect = $("#ml-train-dataset");
    if (trainSelect) trainSelect.value = detail.id;
    const nameInput = $("#ml-train-model-name");
    if (nameInput && !nameInput.dataset.touched) nameInput.value = target ? `${target}-mlp` : "";
    if (!options.keepSplitPreview) renderMlSplitPreview();
    updateMlTrainParamsVisibility();
    if (state.mlPredictRunId) fillMlPredictExample(state.mlPredictRunId).catch(() => {});
  }

  function fillMlTargetFeatures(targetSel, featWrap, columns, target, preferred) {
    const sel = $(targetSel); const wrap = $(featWrap);
    if (!sel || !wrap) return;
    sel.innerHTML = columns.map((c) => `<option value="${esc(c)}" ${c === target ? "selected" : ""}>${esc(c)}</option>`).join("") || `<option value="">无可用列</option>`;
    wrap.innerHTML = mlFeatureChecksHtml(columns, target, preferred, targetSel);
  }

  function refreshFeaturesForTarget(targetSel, featWrap) {
    const detail = state.mlDatasetDetail; if (!detail) return;
    const columns = mlColumns(detail);
    const target = $(targetSel)?.value || "";
    const wrap = $(featWrap);
    if (!wrap) return;
    const current = mlGetCheckedFeatures(wrap).filter((c) => c !== target);
    wrap.innerHTML = mlFeatureChecksHtml(columns, target, current.length ? current : mlSuggestFeatures(columns, target), targetSel);
  }

  function renderMlDatasetDetail() {
    const el = $("#ml-dataset-detail");
    const tag = $("#ml-dataset-detail-tag");
    if (!el) return;
    const d = state.mlDatasetDetail;
    if (!d) { el.innerHTML = `<div class="empty">从左侧选择一个数据集</div>`; if (tag) tag.textContent = "—"; return; }
    const summary = d.summary || {};
    const stats = Array.isArray(summary.stats) ? summary.stats : [];
    const preview = Array.isArray(summary.preview) ? summary.preview : [];
    const cols = mlColumns(d);
    if (tag) tag.textContent = `${d.row_count} 行 · ${cols.length} 列`;
    const statRows = stats.map((s) => `<tr><td class="txt"><b>${esc(s.name)}</b></td><td>${s.count ?? "—"}</td><td>${s.missing ?? 0}</td><td>${fmt(s.mean, 3)}</td><td>${fmt(s.std, 3)}</td><td>${fmt(s.min, 3)}</td><td>${fmt(s.max, 3)}</td><td>${fmt(s.p95, 3)}</td></tr>`).join("");
    const previewCols = cols.slice(0, 12);
    const prevHead = previewCols.map((c) => `<th>${esc(c)}</th>`).join("");
    const prevRows = preview.slice(0, 8).map((row) => `<tr>${previewCols.map((c) => `<td>${row[c] == null ? "—" : fmt(row[c], 4)}</td>`).join("")}</tr>`).join("");
    el.innerHTML = `<div class="dataset-detail">
      <div class="ml-dataset-head">
        <div><h4>${esc(d.name)}</h4><div class="mono">${esc(d.id)} · sha256 ${esc(d.sha256 || "")}</div></div>
        <div class="ml-badges">
          <span class="ml-badge">${esc(mlSourceLabel(d.source))}</span>
          <span class="ml-badge good">${esc(d.row_count)} 行 × ${cols.length} 列</span>
          <button class="btn ghost" type="button" data-download="/api/v1/ml/datasets/${esc(d.id)}/csv" data-filename="ml-dataset-${esc(d.id)}.csv">下载 CSV</button>
          <button class="btn primary" type="button" data-ml-use-dataset="${esc(d.id)}">用于训练 →</button>
        </div>
      </div>
      ${summary.note ? `<div class="ml-note">${esc(summary.note)}</div>` : ""}
      <div class="ml-detail-grid">
        <div class="ml-detail-box"><h5>列统计（均值 / 标准差 / 最小 / 最大 / P95）</h5>
          <div class="ml-table-wrap" style="max-height:250px"><table class="ml-table"><thead><tr><th>列</th><th>有效</th><th>缺失</th><th>均值</th><th>标准差</th><th>最小</th><th>最大</th><th>P95</th></tr></thead><tbody>${statRows}</tbody></table></div>
        </div>
        <div class="ml-detail-box"><h5>前 8 行预览（数值已格式化）</h5>
          <div class="ml-table-wrap" style="max-height:250px"><table class="ml-table"><thead><tr>${prevHead}</tr></thead><tbody>${prevRows || `<tr><td colspan="${previewCols.length}">暂无预览</td></tr>`}</tbody></table></div>
        </div>
      </div>
    </div>`;
  }

  function updateMlDatasetCreateUI() {
    const source = $("#ml-ds-source")?.value || "synthetic_plant";
    $("#ml-ds-synth-params")?.classList.toggle("hidden", source !== "synthetic_plant");
    $("#ml-ds-exp-params")?.classList.toggle("hidden", source !== "experiment");
    $("#ml-ds-upload-params")?.classList.toggle("hidden", source !== "upload");
    const note = $("#ml-ds-create-note");
    if (note) note.textContent = mlSourceNote(source);
  }

  async function createMlDataset() {
    if (!hasRole("operator")) { toast("需要操作员账号才能创建数据集", "warn"); return; }
    if (state.mlDatasetsBusy) return;
    const source = $("#ml-ds-source").value;
    const name = $("#ml-ds-name").value.trim() || ({synthetic_plant: "合成污水厂示例数据集", uci_public: "UCI 公开污水厂 30 天", experiment: "实验样本数据集", upload: "上传数值数据集"})[source];
    const body = {name, source};
    if (source === "synthetic_plant") { body.rows = Number($("#ml-ds-rows").value) || 900; body.seed = Number($("#ml-ds-seed").value) || 42; }
    if (source === "experiment") { body.experiment_id = $("#ml-ds-experiment").value; if (!body.experiment_id) { toast("请先选择一个已完成实验", "warn"); return; } }
    if (source === "upload") { body.csv = $("#ml-ds-csv").value; if (!body.csv.trim()) { toast("请填写或选择 CSV 文件", "warn"); return; } }
    state.mlDatasetsBusy = true;
    const btn = $("#ml-ds-create"); if (btn) btn.disabled = true;
    try {
      const created = await api("/api/v1/ml/datasets", {method: "POST", body: JSON.stringify(body)});
      toast(`数据集已创建：${created.name}（${created.row_count} 行）`);
      state.mlDatasetId = created.id;
      await loadMlDatasets();
      await selectMlDataset(created.id);
    } catch (error) { toast(error.message, "error"); }
    finally { state.mlDatasetsBusy = false; if (btn) btn.disabled = false; }
  }

  // ---------------- split preview
  function readMlSplit(prefix) {
    return {
      train: Number($(`#${prefix}-train`).value),
      val: Number($(`#${prefix}-val`).value),
      test: Number($(`#${prefix}-test`).value),
      seed: Number($(`#${prefix}-seed`).value) || 42,
      order: $(`#${prefix}-order`).value || "chronological",
    };
  }
  function renderMlSplitPreview() {
    const el = $("#ml-split-preview");
    if (!el) return;
    const p = state.mlSplitPreview;
    if (!p) { el.innerHTML = `<div class="hint">选择目标列与特征列后点击「预览划分」，确认完整样本数和 train/val/test 行数。</div>`; return; }
    const total = Math.max(1, Number(p.n_complete) || 0);
    const pct = (n) => `${(Number(n) / total * 100).toFixed(1)}%`;
    el.innerHTML = `<div class="ml-split-bar"><div class="seg-train" style="width:${pct(p.n_train)}"></div><div class="seg-val" style="width:${pct(p.n_val)}"></div><div class="seg-test" style="width:${pct(p.n_test)}"></div></div>
      <div class="ml-split-legend">
        <span><i style="background:#0f766e"></i>训练集 <b>${p.n_train}</b> 行</span>
        <span><i style="background:#5f9ea6"></i>验证集 <b>${p.n_val}</b> 行</span>
        <span><i style="background:#d9a441"></i>测试集 <b>${p.n_test}</b> 行</span>
        <span>完整样本 <b>${p.n_complete}</b> / 总行 <b>${p.n_total ?? "—"}</b></span>
        <span>顺序 <b>${esc(p.split?.order || "—")}</b> · seed <b>${esc(p.split?.seed ?? "—")}</b></span>
      </div>
      <div class="hint" style="margin-top:6px">${esc(p.note || "")}${Array.isArray(p.example_rows) && p.example_rows.length ? ` · 样本行索引 ${p.example_rows.join(", ")}` : ""}</div>`;
  }
  async function previewMlSplit() {
    const id = state.mlDatasetId;
    if (!id) { toast("先选择一个 ML 数据集", "warn"); return; }
    const target = $("#ml-split-target").value;
    const features = mlGetCheckedFeatures($("#ml-split-features"));
    if (!target) { toast("先选择目标列", "warn"); return; }
    if (!features.length) { toast("至少选择一个特征列", "warn"); return; }
    try {
      const res = await api(`/api/v1/ml/datasets/${encodeURIComponent(id)}/split`, {method: "POST", body: JSON.stringify({target, features, split: readMlSplit("ml-split")})});
      state.mlSplitPreview = {...res, n_total: state.mlDatasetDetail?.row_count};
      renderMlSplitPreview();
    } catch (error) { toast(error.message, "error"); }
  }
  function bringSplitToTrain() {
    const detail = state.mlDatasetDetail;
    if (!detail) { toast("先选择一个数据集", "warn"); return; }
    const target = $("#ml-split-target").value;
    const features = mlGetCheckedFeatures($("#ml-split-features"));
    const split = readMlSplit("ml-split");
    state.mlTrainDatasetId = detail.id;
    const dsSel = $("#ml-train-dataset"); if (dsSel) dsSel.value = detail.id;
    fillMlTargetFeatures("#ml-train-target", "#ml-train-features", mlColumns(detail), target, features);
    $("#ml-train-train").value = split.train; $("#ml-train-val").value = split.val; $("#ml-train-test").value = split.test;
    $("#ml-train-seed").value = split.seed; $("#ml-train-order").value = split.order;
    const nameInput = $("#ml-train-model-name"); if (nameInput && target) nameInput.value = `${target}-mlp`;
    switchMlSub("train");
    toast("已带入训练表单；可继续选择模型并开始训练");
  }

  // ---------------- training runs
  async function loadMlRuns(options = {}) {
    const payload = await api("/api/v1/ml/runs?limit=100");
    state.mlRuns = Array.isArray(payload.items) ? payload.items : [];
    renderMlRunList();
    renderMlKpis();
    renderMlRegistry();
    populateMlRunSelectors();
    if (state.mlRuns.length && !state.mlRunId) {
      const first = state.mlRuns.find((r) => r.status === "succeeded") || state.mlRuns[0];
      await selectMlRun(first.id, {quiet: true});
    } else if (state.mlRunId) {
      const current = state.mlRuns.find((r) => r.id === state.mlRunId);
      if (!current) { state.mlRunId = null; state.mlRunDetail = null; renderMlRunDetail(); }
      else {
        await selectMlRun(current.id, {quiet: true, silent: true});
      }
    }
    scheduleMlPoll();
  }

  function scheduleMlPoll() {
    clearTimeout(state.mlPollTimer);
    if (!state.mlRuns.some((r) => ["queued", "running"].includes(r.status))) return;
    state.mlPollTimer = setTimeout(() => { if (state.tab === "ml") loadMlRuns({quiet: true}).catch(() => {}); }, 1200);
  }

  function renderMlRunList() {
    const el = $("#ml-run-list");
    if (!el) return;
    const count = $("#ml-run-count");
    if (count) count.textContent = state.mlRuns.length ? `${state.mlRuns.length} 条` : "—";
    if (!state.mlRuns.length) { el.innerHTML = `<div class="empty">还没有训练任务<small>左侧配置数据集、特征与模型后点「开始训练」</small></div>`; return; }
    el.innerHTML = state.mlRuns.map((r) => {
      const test = r.metrics?.test || {};
      const running = ["queued", "running"].includes(r.status);
      return `<button class="queue-item ml-run-item ${r.id === state.mlRunId ? "active" : ""}" type="button" data-ml-run="${esc(r.id)}">
        <span class="q-top"><span class="q-name" title="${esc(r.name)}">${esc(r.name)}</span><span class="ai-badge ${r.status === "succeeded" ? "good" : r.status === "failed" ? "bad" : ""}">${esc(ML_STATUS_LABELS[r.status] || r.status)}</span></span>
        <span class="q-sub"><span>${esc(mlModelLabel(r.model_kind))}</span><span>${esc(r.target)}</span><span>${r.status === "succeeded" ? `RMSE ${fmt(test.rmse, 3)} · R² ${fmt(test.r2, 3)}` : running ? "训练中…" : esc(String(r.error || "").slice(0, 40))}</span></span>
        ${(r.stage === "champion" || r.metrics?.device || r.device) ? `<span class="ml-run-tags">${r.stage === "champion" ? `<span class="ml-badge champ">冠军 · ${esc(r.model_name)}</span>` : ""}${(() => { const dev = r.metrics?.device || r.device; if (!dev || !dev.backend_used) return ""; if (dev.degraded) return `<span class="ml-badge warn" title="${esc(dev.reason || "")}">CPU 降级</span>`; if (dev.backend_used !== "cpu") return `<span class="ml-badge good">${esc(dev.backend_label || mlDeviceBackendLabel(dev.backend_used))}</span>`; return ""; })()}</span>` : ""}
      </button>`;
    }).join("");
  }

  function populateMlRunSelectors() {
    const succeeded = state.mlRuns.filter((r) => r.status === "succeeded");
    const select = $("#ml-predict-run");
    if (select) {
      const current = state.mlPredictRunId || select.value || "";
      select.innerHTML = succeeded.length
        ? succeeded.map((r) => `<option value="${esc(r.id)}">${esc(r.model_name)} · ${esc(mlModelLabel(r.model_kind))} · ${esc(r.target)}${r.stage === "champion" ? " · 冠军" : ""}</option>`).join("")
        : `<option value="">没有成功模型</option>`;
      if (succeeded.some((r) => r.id === current)) select.value = current;
      else if (succeeded.length) select.value = succeeded.find((r) => r.stage === "champion")?.id || succeeded[0].id;
      const chosen = select.value;
      if (chosen && chosen !== state.mlPredictRunId) { state.mlPredictRunId = chosen; }
      if (chosen) fillMlPredictExample(chosen, {soft: true}).catch(() => {});
    }
  }

  async function selectMlRun(id, options = {}) {
    state.mlRunId = id;
    renderMlRunList();
    const detail = await api(`/api/v1/ml/runs/${encodeURIComponent(id)}`);
    if (state.mlRunId !== id) return;
    state.mlRunDetail = detail;
    renderMlRunDetail();
    if (state.mlSub === "registry") renderMlRegistry();
  }

  function updateMlTrainParamsVisibility() {
    const kind = $("#ml-train-model")?.value || "mlp";
    $("#ml-params-mlp")?.classList.toggle("hidden", kind !== "mlp");
    $("#ml-params-ridge")?.classList.toggle("hidden", kind !== "ridge");
    $("#ml-params-rf")?.classList.toggle("hidden", kind !== "random_forest");
    const deviceField = $("#ml-train-device")?.closest(".field");
    if (deviceField) deviceField.classList.toggle("ml-device-not-applicable", kind !== "mlp");
    mlUpdateTrainDeviceHint();
  }

  function buildMlRunPayload() {
    const datasetId = $("#ml-train-dataset").value;
    const target = $("#ml-train-target").value;
    const features = mlGetCheckedFeatures($("#ml-train-features"));
    const kind = $("#ml-train-model").value;
    if (!datasetId) throw new Error("先选择 ML 数据集");
    if (!target) throw new Error("先选择目标列");
    if (!features.length) throw new Error("至少选择一个特征列");
    if (features.includes(target)) throw new Error("目标列不能同时作为特征（防止泄漏）");
    const params = {};
    if (kind === "ridge") params.alpha = Number($("#ml-ridge-alpha").value);
    if (kind === "mlp") {
      params.hidden_layers = String($("#ml-mlp-layers").value || "24,12").split(/[,\s]+/).map(Number).filter((n) => Number.isInteger(n) && n > 0);
      params.epochs = Number($("#ml-mlp-epochs").value);
      params.learning_rate = Number($("#ml-mlp-lr").value);
      params.l2 = Number($("#ml-mlp-l2").value);
    }
    if (kind === "random_forest") {
      params.n_trees = Number($("#ml-rf-trees").value);
      const depthRaw = $("#ml-rf-depth").value.trim();
      if (depthRaw !== "") params.max_depth = Number(depthRaw);
      params.min_samples_leaf = 2;
    }
    params.device = $("#ml-train-device")?.value || "auto";
    const split = {
      train: Number($("#ml-train-train").value), val: Number($("#ml-train-val").value), test: Number($("#ml-train-test").value),
      seed: Number($("#ml-train-seed").value) || 42, order: $("#ml-train-order").value || "chronological",
    };
    return {
      name: $("#ml-train-name").value.trim(),
      dataset_id: datasetId,
      target,
      features,
      model_kind: kind,
      model_name: $("#ml-train-model-name").value.trim(),
      params,
      split,
    };
  }

  function paramsRequestedGpu(device) {
    const value = String(device || "auto").toLowerCase();
    return value !== "cpu";
  }

  async function startMlTraining() {
    if (!hasRole("operator")) { toast("需要操作员账号才能启动训练", "warn"); return; }
    let body;
    try { body = buildMlRunPayload(); } catch (error) { toast(error.message, "warn"); return; }
    const btn = $("#ml-train-start"); if (btn) btn.disabled = true;
    try {
      const res = await api("/api/v1/ml/runs", {method: "POST", body: JSON.stringify(body)});
      const run = res.run || res;
      toast(`训练任务已提交：${run.name}`);
      if (body.model_kind === "mlp" && paramsRequestedGpu(body.params.device) && state.mlDevice && !state.mlDevice.gpu_available) {
        toast(`GPU 不可用，本任务将降级为 CPU 训练${state.mlDevice.reason ? "：" + state.mlDevice.reason : ""}`, "warn");
      }
      state.mlRunId = run.id;
      await loadMlRuns();
      await selectMlRun(run.id);
    } catch (error) { toast(error.message, "error"); }
    finally { if (btn) btn.disabled = false; }
  }

  function mlMetricCard(title, m) {
    if (!m) return "";
    return `<div class="ml-metric-card"><h5>${esc(title)} <span>n=${esc(m.n ?? "—")}</span></h5>
      <div class="ml-metric-row">
        <div><span>MAE</span><b>${fmt(m.mae, 4)}</b></div>
        <div><span>RMSE</span><b>${fmt(m.rmse, 4)}</b></div>
        <div><span>R²</span><b class="${Number(m.r2) >= 0.8 ? "best" : ""}">${fmt(m.r2, 4)}</b></div>
        <div><span>MAPE %</span><b>${m.mape_pct == null ? "—" : fmt(m.mape_pct, 2)}</b></div>
        <div><span>Max Abs</span><b>${fmt(m.max_abs_error, 4)}</b></div>
      </div>
    </div>`;
  }

  function mlLineChartSvg(seriesList, opts = {}) {
    const W = 720, H = 236, L = 52, R = 16, T = 22, B = 30;
    const usable = seriesList.map((s) => ({...s, pts: (s.points || []).filter((p) => Number.isFinite(Number(p.x)) && Number.isFinite(Number(p.y)))}));
    const all = usable.flatMap((s) => s.pts);
    if (!all.length) return `<div class="chart-empty">${esc(opts.empty || "暂无曲线数据")}</div>`;
    let xs = all.map((p) => Number(p.x)), ys = all.map((p) => Number(p.y));
    let xmin = Math.min(...xs), xmax = Math.max(...xs), ymin = Math.min(...ys), ymax = Math.max(...ys);
    if (xmax - xmin < 1e-9) { xmax += 1; xmin -= 1; }
    if (ymax - ymin < 1e-9) { ymax += Math.max(1, Math.abs(ymax) * 0.05); ymin -= Math.max(1, Math.abs(ymin) * 0.05); }
    const pad = (ymax - ymin) * 0.12; ymax += pad; ymin -= pad;
    const x = (v) => L + ((v - xmin) / (xmax - xmin)) * (W - L - R);
    const y = (v) => T + ((ymax - v) / (ymax - ymin)) * (H - T - B);
    const grid = [0, 0.25, 0.5, 0.75, 1].map((f) => {
      const val = ymax - (ymax - ymin) * f; const yy = T + f * (H - T - B);
      return `<line x1="${L}" y1="${yy.toFixed(1)}" x2="${W - R}" y2="${yy.toFixed(1)}" stroke="#e1eceb" stroke-dasharray="3 4"/><text x="${L - 6}" y="${(yy + 4).toFixed(1)}" text-anchor="end" font-size="10.5" fill="#7a929b" font-family="monospace">${fmt(val, opts.decimals ?? 2)}</text>`;
    }).join("");
    const xTicks = [0, 0.5, 1].map((f) => {
      const val = xmin + (xmax - xmin) * f;
      return `<text x="${x(val).toFixed(1)}" y="${H - 8}" text-anchor="middle" font-size="10.5" fill="#7a929b" font-family="monospace">${fmt(val, opts.xDecimals ?? 0)}</text>`;
    }).join("");
    const lines = usable.map((s) => {
      if (!s.pts.length) return "";
      const d = s.pts.map((p, i) => `${i ? "L" : "M"}${x(Number(p.x)).toFixed(1)} ${y(Number(p.y)).toFixed(1)}`).join(" ");
      const last = s.pts[s.pts.length - 1];
      return `<path d="${d}" fill="none" stroke="${s.color || "#0f766e"}" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/>${s.dots === false ? "" : `<circle cx="${x(Number(last.x)).toFixed(1)}" cy="${y(Number(last.y)).toFixed(1)}" r="3" fill="${s.color || "#0f766e"}"/>`}`;
    }).join("");
    const legend = usable.filter((s) => s.name).map((s) => `<span style="display:inline-flex;align-items:center;gap:4px;margin-right:10px"><i style="display:inline-block;width:10px;height:3px;background:${s.color || "#0f766e"};border-radius:2px"></i>${esc(s.name)}</span>`).join("");
    return `<svg viewBox="0 0 ${W} ${H}" role="img" aria-label="${esc(opts.aria || "图表")}"><rect width="${W}" height="${H}" fill="#fff"/>${grid}${xTicks}${lines}${legend ? `<foreignObject x="${L}" y="4" width="${W - L - R}" height="16"><div xmlns="http://www.w3.org/1999/xhtml" style="font:10.5px monospace;color:#5d7884">${legend}</div></foreignObject>` : ""}${opts.xLabel ? `<text x="${W - R}" y="${H - 8}" text-anchor="end" font-size="10.5" fill="#7a929b">${esc(opts.xLabel)}</text>` : ""}</svg>`;
  }

  function mlCurveSvg(curve) {
    const points = Array.isArray(curve) ? curve.filter((p) => p && (Number.isFinite(Number(p.train_loss)) || Number.isFinite(Number(p.val_loss)))) : [];
    if (points.length < 2) return `<div class="chart-empty">该模型为闭式/集成拟合，无逐轮 loss 曲线；测试集评估见上方卡片。</div>`;
    return mlLineChartSvg([
      {name: "train MSE", color: "#0f766e", points: points.map((p) => ({x: p.epoch, y: p.train_loss}))},
      {name: "val MSE", color: "#d9a441", points: points.map((p) => ({x: p.epoch, y: p.val_loss}))},
    ], {decimals: 3, xLabel: "epoch", aria: "训练与验证损失曲线"});
  }

  function mlPredSvg(predictions) {
    const sample = Array.isArray(predictions?.sample) ? predictions.sample : [];
    if (!sample.length) return `<div class="chart-empty">暂无测试集预测样例</div>`;
    return mlLineChartSvg([
      {name: "实际值", color: "#23414c", points: sample.map((p) => ({x: p.row_index, y: p.actual})), dots: false},
      {name: "预测值", color: "#0f766e", points: sample.map((p) => ({x: p.row_index, y: p.predicted})), dots: false},
    ], {decimals: 3, xDecimals: 0, xLabel: "测试行索引", aria: "测试集实际值与预测值"});
  }

  function mlImportanceHtml(importance) {
    const items = Array.isArray(importance) ? importance.slice(0, 10) : [];
    if (!items.length) return `<div class="chart-empty">暂无特征重要性</div>`;
    return `<div class="ml-importance">` + items.map((it) => `<div class="ml-imp-row"><span title="${esc(it.name)}">${esc(it.name)}</span><span class="ml-imp-bar"><i style="width:${Math.max(1, Math.min(100, Number(it.importance) * 100)).toFixed(1)}%"></i></span><b>${(Number(it.importance) * 100).toFixed(1)}%</b></div>`).join("") + `</div>`;
  }

  function mlPredTable(predictions) {
    const sample = Array.isArray(predictions?.sample) ? predictions.sample : [];
    if (!sample.length) return `<div class="hint">暂无预测样例</div>`;
    return `<div class="ml-table-wrap" style="max-height:220px"><table class="ml-table"><thead><tr><th>行</th><th>实际值</th><th>预测值</th><th>残差</th></tr></thead><tbody>${sample.slice(0, 20).map((p) => `<tr><td>${esc(p.row_index)}</td><td>${fmt(p.actual, 4)}</td><td>${fmt(p.predicted, 4)}</td><td>${fmt(p.residual, 4)}</td></tr>`).join("")}</tbody></table></div>`;
  }

  function renderMlRunDetail() {
    const el = $("#ml-run-detail");
    const tag = $("#ml-run-detail-tag");
    if (!el) return;
    const r = state.mlRunDetail;
    if (!r) { el.innerHTML = `<div class="empty">选择一条训练任务查看指标、曲线、预测与特征重要性</div>`; if (tag) tag.textContent = "—"; return; }
    const m = r.metrics || {};
    const test = m.test || {};
    const split = m.split || r.split || {};
    if (tag) tag.textContent = `${mlModelLabel(r.model_kind)} · ${ML_STATUS_LABELS[r.status] || r.status}`;
    const features = Array.isArray(r.features) ? r.features : [];
    const params = r.params || {};
    const stageBadge = r.stage === "champion" ? `<span class="ml-badge champ">冠军</span>` : r.stage === "archived" ? `<span class="ml-badge">已归档</span>` : `<span class="ml-badge blue">候选</span>`;
    const statusBadge = `<span class="ml-badge ${r.status === "succeeded" ? "good" : r.status === "failed" ? "bad" : "warn"}">${esc(ML_STATUS_LABELS[r.status] || r.status)}</span>`;
    const canPromote = r.status === "succeeded" && r.stage !== "champion";
    const actions = `<div class="ml-badges">${statusBadge}${stageBadge}
      ${r.status === "succeeded" ? `<button class="btn ghost" type="button" data-download="/api/v1/ml/runs/${esc(r.id)}/report.md" data-filename="ml-run-${esc(r.id)}.md">下载报告 MD</button>` : ""}
      ${canPromote ? `<button class="btn primary" type="button" data-ml-promote="${esc(r.id)}">晋级冠军</button>` : ""}</div>`;
    const dev = m.device || r.device || null;
    const deviceWarning = dev && dev.degraded
      ? `<div class="ml-note ml-device-warn"><b>GPU 不可用，已降级为 CPU 训练：</b>${esc(dev.reason || "当前设备不支持 GPU 加速")}<small>请求设备：${esc(dev.requested || "auto")} · 实际后端：${esc(dev.backend_label || mlDeviceBackendLabel(dev.backend_used))} · CPU ${esc(dev.cpu_cores ?? "—")} 核</small></div>`
      : "";
    const deviceRow = dev
      ? `<div><span>训练设备</span><span>请求 ${esc(dev.requested || "auto")} → 实际 ${esc(dev.backend_label || mlDeviceBackendLabel(dev.backend_used))}${dev.degraded ? " · 已降级 CPU" : ""}</span></div><div><span>设备说明</span><span>${esc(dev.message || "—")}</span></div>`
      : "";
    const body = r.status === "failed" ? `<div class="ml-note" style="border-color:#f0c4c4;background:#fdf3f3;color:#8d2c2c"><b>训练失败：</b>${esc(r.error || "未知错误")}</div>`
      : r.status !== "succeeded" ? `<div class="ml-note">任务${esc(ML_STATUS_LABELS[r.status] || r.status)}，后台训练中；页面会自动刷新指标与曲线。</div>`
      : `${deviceWarning}<div class="ml-metrics">${mlMetricCard("训练集", m.train)}${mlMetricCard("验证集", m.val)}${mlMetricCard("测试集", m.test)}</div>
        <div class="ml-charts">
          <div class="ml-chart-box"><h5>训练曲线 <small>MSE · train / val</small></h5>${mlCurveSvg(r.curve)}</div>
          <div class="ml-chart-box"><h5>测试集预测 vs 实际 <small>前 ${Math.min(60, r.predictions?.total || 0)} 行</small></h5>${mlPredSvg(r.predictions)}</div>
          <div class="ml-chart-box"><h5>置换特征重要性 <small>测试集 RMSE 增加 · top 10</small></h5>${mlImportanceHtml(r.importance)}</div>
          <div class="ml-chart-box"><h5>测试集预测样例 <small>实际 / 预测 / 残差</small></h5>${mlPredTable(r.predictions)}</div>
        </div>
        <div class="ml-detail-grid">
          <div class="ml-detail-box"><h5>数据与划分</h5><div class="ml-kv">
            <div><span>数据集</span><span>${esc(r.dataset_id)}</span></div>
            <div><span>目标列</span><span>${esc(r.target)}</span></div>
            <div><span>特征列（${features.length}）</span><span title="${esc(features.join(", "))}">${esc(features.join(", "))}</span></div>
            <div><span>完整样本 / train / val / test</span><span>${esc(split.n_complete ?? "—")} / ${esc(split.n_train ?? "—")} / ${esc(split.n_val ?? "—")} / ${esc(split.n_test ?? "—")}</span></div>
            <div><span>划分顺序 / seed</span><span>${esc(split.order ?? "—")} · ${esc(split.seed ?? "—")}</span></div>
            <div><span>split sha256</span><span title="${esc(split.split_sha256 || "")}">${esc(String(split.split_sha256 || "").slice(0, 24))}…</span></div>
          </div></div>
          <div class="ml-detail-box"><h5>模型与超参数</h5><div class="ml-kv">
            <div><span>模型</span><span>${esc(mlModelLabel(r.model_kind))} · ${esc(r.model_name)}</span></div>
            <div><span>状态 / 阶段</span><span>${esc(ML_STATUS_LABELS[r.status] || r.status)} / ${esc(ML_STATUS_LABELS[r.stage] || r.stage)}</span></div>
            <div><span>超参数</span><span>${esc(JSON.stringify(params))}</span></div>
            <div><span>开始 / 完成</span><span>${esc(mlTime(r.started_at))} → ${esc(mlTime(r.finished_at))}</span></div>
            <div><span>操作者</span><span>${esc(r.actor || "—")}</span></div>
            ${deviceRow}
            <div><span>测试 RMSE / R²</span><span>${fmt(test.rmse, 4)} / ${fmt(test.r2, 4)}</span></div>
          </div></div>
        </div>`;
    el.innerHTML = `<div class="ml-run-detail-head">
      <div><h4>${esc(r.name)}</h4><div class="mono">${esc(r.id)} · ${esc(r.dataset_id)} · ${esc(r.target)}</div></div>
      ${actions}
    </div>${body}`;
  }

  async function promoteMlRun(id) {
    if (!hasRole("operator")) { toast("需要操作员账号才能晋级模型", "warn"); return; }
    try {
      await api(`/api/v1/ml/runs/${encodeURIComponent(id)}/promote`, {method: "POST", body: "{}"});
      toast("已晋级为冠军模型（同 model_name 的旧冠军归档）");
      await loadMlRuns();
      await selectMlRun(id);
      renderMlRegistry();
    } catch (error) { toast(error.message, "error"); }
  }

  // ---------------- registry + inference
  function renderMlRegistry() {
    const el = $("#ml-registry-list");
    const champEl = $("#ml-champion-card");
    if (!el || !champEl) return;
    const succeeded = state.mlRuns.filter((r) => r.status === "succeeded");
    const champions = succeeded.filter((r) => r.stage === "champion");
    if (!succeeded.length) {
      champEl.innerHTML = `<div class="empty">还没有成功模型<small>先在「训练与评估」完成一次 Ridge / MLP / 随机森林训练</small></div>`;
      el.innerHTML = "";
      return;
    }
    champEl.innerHTML = champions.length ? champions.map((r) => {
      const test = r.metrics?.test || {};
      return `<div class="ml-champion-card"><h4><span class="ml-badge champ">冠军</span>${esc(r.model_name)} <span class="ml-badge">${esc(mlModelLabel(r.model_kind))}</span></h4>
        <p>目标 ${esc(r.target)} · 数据集 ${esc(r.dataset_id)} · 训练于 ${esc(mlTime(r.finished_at || r.created_at))}</p>
        <div class="vals"><span>RMSE <b>${fmt(test.rmse, 4)}</b></span><span>R² <b>${fmt(test.r2, 4)}</b></span><span>MAE <b>${fmt(test.mae, 4)}</b></span><span>MAPE <b>${test.mape_pct == null ? "—" : fmt(test.mape_pct, 2) + "%"}</b></span></div>
        <div class="ml-actions"><button class="btn ghost" type="button" data-ml-open-run="${esc(r.id)}">查看训练详情 →</button></div></div>`;
    }).join("") : `<div class="empty">还没有冠军模型<small>在训练详情或下方列表点「晋级冠军」即可发布某个 model_name 的冠军</small></div>`;
    const rows = succeeded.map((r) => {
      const test = r.metrics?.test || {};
      const badge = r.stage === "champion" ? `<span class="ml-badge champ">冠军</span>` : r.stage === "archived" ? `<span class="ml-badge">归档</span>` : `<span class="ml-badge blue">候选</span>`;
      return `<div class="ml-reg-row" data-ml-open-run="${esc(r.id)}">
        <div class="name"><span title="${esc(r.name)}">${esc(r.name)}</span><small>${esc(r.model_name)} · ${esc(r.id)}</small></div>
        <div class="m"><span>模型 / 目标</span><b>${esc(mlModelLabel(r.model_kind))} → ${esc(r.target)}</b></div>
        <div class="m"><span>测试 RMSE</span><b>${fmt(test.rmse, 4)}</b></div>
        <div class="m"><span>测试 R² · MAE</span><b>${fmt(test.r2, 4)} · ${fmt(test.mae, 4)}</b></div>
        <div class="acts">${badge}${r.stage !== "champion" ? `<button class="btn ghost" type="button" data-ml-promote="${esc(r.id)}">晋级</button>` : ""}<button class="btn ghost" type="button" data-ml-open-run="${esc(r.id)}">详情</button></div>
      </div>`;
    }).join("");
    el.innerHTML = rows;
  }

  async function fillMlPredictExample(runId, options = {}) {
    if (!runId) return;
    state.mlPredictRunId = runId;
    const run = await api(`/api/v1/ml/runs/${encodeURIComponent(runId)}`);
    const dataset = await api(`/api/v1/ml/datasets/${encodeURIComponent(run.dataset_id)}`);
    const preview = Array.isArray(dataset.summary?.preview) ? dataset.summary.preview[0] : null;
    const features = Array.isArray(run.features) ? run.features : [];
    const ta = $("#ml-predict-row");
    if (!ta || !preview) return;
    const obj = {};
    features.forEach((f) => { if (preview[f] != null) obj[f] = preview[f]; });
    ta.value = JSON.stringify(obj, null, 2);
    const note = $("#ml-predict-note");
    if (note) note.textContent = `已从数据集 ${dataset.name} 首行填入 ${features.length} 个特征；可修改后运行推理（模型 ${run.model_name} · ${run.target}）。`;
  }

  async function runMlPredict() {
    const runId = $("#ml-predict-run")?.value;
    if (!runId) { toast("先选择一个成功模型", "warn"); return; }
    let row;
    try { row = JSON.parse($("#ml-predict-row").value); } catch (_) { toast("特征 JSON 格式不正确", "warn"); return; }
    if (!row || typeof row !== "object" || Array.isArray(row)) { toast("需要一个 JSON 对象（特征名 → 数值）", "warn"); return; }
    try {
      const res = await api(`/api/v1/ml/runs/${encodeURIComponent(runId)}/predict`, {method: "POST", body: JSON.stringify({rows: [row]})});
      const out = $("#ml-predict-result");
      if (out) { out.classList.remove("hidden"); out.textContent = JSON.stringify(res, null, 2); }
      toast(`推理完成：${res.model_name} 预测 ${res.target} = ${fmt(res.predictions?.[0], 4)}`);
    } catch (error) { toast(error.message, "error"); }
  }

  // =======================================================================
  // 可视化流程编排（Cytoscape DAG）
  // =======================================================================
  function wfNodeDefaultParams(kind) {
    return ({
      "data.load": {},
      "data.split": {train: 0.7, val: 0.15, test: 0.15, seed: 42, order: "chronological"},
      "model.train": {model_kind: "mlp", epochs: 180, learning_rate: 0.01, l2: 0.0001, hidden_layers: [24, 12]},
      "model.evaluate": {},
      "control.gate": {max_rmse: 3.0},
      "model.register": {},
      "audit.log": {message: "workflow gate passed"},
    })[kind] || {};
  }
  function wfNodeKindLabel(kind) {
    const item = (state.mlTemplates?.node_types || []).find((n) => (Array.isArray(n) ? n[0] : n.type) === kind);
    if (!item) return kind;
    return Array.isArray(item) ? `${item[1]}` : `${item.label}`;
  }

  async function loadWorkflowTemplates() {
    if (state.mlTemplates) return state.mlTemplates;
    const payload = await api("/api/v1/workflows/templates");
    state.mlTemplates = payload;
    const select = $("#wf-template");
    if (select) {
      select.innerHTML = (payload.templates || []).map((t) => `<option value="${esc(t.id)}">${esc(t.name)}</option>`).join("");
    }
    const palette = $("#wf-palette-list");
    if (palette) {
      palette.innerHTML = (payload.node_types || []).map((item) => {
        const kind = Array.isArray(item) ? item[0] : item.type;
        const label = Array.isArray(item) ? item[1] : item.label;
        return `<button class="wf-add" type="button" data-wf-add="${esc(kind)}" title="添加节点：${esc(label)}"><b>${esc(label)}</b><small>${esc(kind)}</small></button>`;
      }).join("");
    }
    return payload;
  }

  async function loadWorkflows(options = {}) {
    const payload = await api("/api/v1/workflows?limit=100");
    state.workflows = Array.isArray(payload.items) ? payload.items : [];
    renderMlKpis();
    const select = $("#wf-select");
    if (select) {
      const current = state.workflowId || select.value || "";
      select.innerHTML = `<option value="">新建未保存流程</option>` + state.workflows.map((w) => `<option value="${esc(w.id)}">${esc(w.name)} · v${w.version} · ${w.node_count} 节点</option>`).join("");
      if (state.workflows.some((w) => w.id === current)) select.value = current;
      else select.value = "";
    }
    const runList = $("#wf-run-list");
    if (runList) loadWorkflowRuns().catch(() => {});
  }

  async function ensureWorkflowLoaded() {
    await loadWorkflowTemplates();
    if (!state.workflows.length) await loadWorkflows({quiet: true});
    if (!state.wfDraft) {
      const first = state.mlTemplates?.templates?.[0];
      if (first) wfApplyTemplate(first, {keepName: false});
    } else {
      wfEnsureCy();
      wfRenderGraph();
    }
    const cy = wfEnsureCy();
    if (cy) setTimeout(() => cy.resize(), 60);
  }

  function wfSetStatus(text, tone = "") {
    const el = $("#wf-status-tag");
    if (el) el.textContent = text;
    const hint = $("#wf-canvas-hint");
    if (hint && tone) hint.textContent = tone;
  }

  function wfApplyTemplate(tpl, options = {}) {
    if (!tpl) return;
    state.workflowId = options.keepWorkflow ? state.workflowId : null;
    state.wfDraft = {name: tpl.name || "未命名流程", description: tpl.description || "", definition: clone(tpl.definition || {nodes: [], edges: []})};
    state.wfDirty = true; state.wfSelectedNode = null; state.wfSelectedEdge = null; state.wfConnectFrom = null; state.wfConnectMode = false;
    const select = $("#wf-select"); if (select && !options.keepWorkflow) select.value = "";
    const name = $("#wf-name"); if (name) name.value = state.wfDraft.name;
    const desc = $("#wf-desc"); if (desc) desc.value = state.wfDraft.description;
    const tplSel = $("#wf-template"); if (tplSel && tpl.id) tplSel.value = tpl.id;
    wfEnsureCy(); wfRenderGraph({fit: true});
    $("#wf-node-editor-body").innerHTML = `<div class="empty">选择一个节点</div>`;
    wfUpdateConnectButton();
    wfSetStatus("模板已载入（未保存）", "节点可拖动；点击选中节点/连线后可在右侧编辑参数");
  }

  function wfNewDraft() {
    const tplId = $("#wf-template")?.value;
    const tpl = (state.mlTemplates?.templates || []).find((t) => t.id === tplId) || state.mlTemplates?.templates?.[0];
    if (tpl) wfApplyTemplate(tpl, {keepName: false});
    else { state.wfDraft = {name: "新流程", description: "", definition: {nodes: [], edges: []}}; wfRenderGraph({fit: true}); }
  }

  async function wfSelectWorkflow(id) {
    if (!id) { wfNewDraft(); return; }
    try {
      const wf = await api(`/api/v1/workflows/${encodeURIComponent(id)}`);
      state.workflowId = wf.id;
      state.wfDraft = {name: wf.name, description: wf.description || "", definition: wf.definition || {nodes: [], edges: []}};
      state.wfDirty = false; state.wfSelectedNode = null; state.wfSelectedEdge = null; state.wfConnectFrom = null; state.wfConnectMode = false;
      $("#wf-name").value = wf.name; $("#wf-desc").value = wf.description || "";
      wfEnsureCy(); wfRenderGraph({fit: true});
      $("#wf-node-editor-body").innerHTML = `<div class="empty">选择一个节点</div>`;
      wfUpdateConnectButton();
      wfSetStatus(`已加载 ${wf.name} · v${wf.version}`);
      const runs = await api("/api/v1/workflow-runs?limit=30");
      state.wfRuns = (runs.items || []).filter((r) => r.workflow_id === wf.id);
      renderWorkflowRuns();
      if (state.wfRuns.length && !state.wfRuns.some((r) => r.id === state.wfRunId)) {
        state.wfRunId = state.wfRuns[0].id;
        state.wfRun = state.wfRuns[0];
        if (state.wfRun?.params?.dataset_id) {
          const dsSel = $("#wf-run-dataset"); if (dsSel) dsSel.value = state.wfRun.params.dataset_id;
        }
        if (state.wfRun?.params?.target) {
          const tgt = $("#wf-run-target"); if (tgt) tgt.value = state.wfRun.params.target;
        }
        renderWorkflowRun();
        if (["queued", "running"].includes(state.wfRun.status)) pollWorkflowRun(state.wfRun.id);
      }
    } catch (error) { toast(error.message, "error"); }
  }

  function wfEnsureCy() {
    if (state.wfCy) return state.wfCy;
    const container = $("#wf-graph");
    if (!container) return null;
    if (!window.cytoscape) {
      container.innerHTML = `<div class="wf-empty">Cytoscape 尚未加载，无法渲染流程图</div>`;
      return null;
    }
    const cy = window.cytoscape({
      container,
      elements: [],
      layout: {name: "preset", fit: false},
      style: [
        {selector: "node", style: {
          "shape": "round-rectangle", "width": 148, "height": 50, "background-color": "data(color)",
          "label": "data(label)", "color": "#ffffff", "font-size": 11, "font-weight": 600, "text-wrap": "wrap",
          "text-max-width": 126, "text-valign": "center", "text-halign": "center", "border-width": 2,
          "border-color": "#ffffff", "overlay-padding": 5,
        }},
        {selector: "node:selected", style: {"border-width": 4, "border-color": "#f2c94c", "underlay-color": "#0f766e", "underlay-padding": 5, "underlay-opacity": 0.14}},
        {selector: "node.wf-connect-from", style: {"border-width": 4, "border-color": "#29d3c2"}},
        {selector: "edge", style: {
          "width": 2.2, "line-color": "#7ea3a8", "target-arrow-color": "#7ea3a8", "target-arrow-shape": "triangle",
          "curve-style": "bezier", "arrow-scale": 1.1,
        }},
        {selector: "edge:selected", style: {"line-color": "#0f766e", "target-arrow-color": "#0f766e", "width": 3.4}},
        {selector: "node:active", style: {"overlay-opacity": 0, "underlay-opacity": 0}},
      ],
      minZoom: 0.35, maxZoom: 2.2, wheelSensitivity: 0.25,
    });
    cy.on("tap", "node", (event) => {
      const node = event.target;
      const id = node.id();
      if (state.wfConnectMode) {
        if (!state.wfConnectFrom) {
          state.wfConnectFrom = id;
          cy.nodes().removeClass("wf-connect-from"); node.addClass("wf-connect-from");
          const hint = $("#wf-mode-note"); if (hint) hint.textContent = `已选起点「${node.data("label")}」，再点击终点节点建立有向边（Esc 退出）。`;
        } else {
          const from = state.wfConnectFrom;
          state.wfConnectFrom = null;
          cy.nodes().removeClass("wf-connect-from");
          if (from !== id) {
            wfSyncDraftFromGraph();
            const def = state.wfDraft.definition;
            if (!def.edges.some((e) => e.from === from && e.to === id)) {
              def.edges.push({from, to: id});
              state.wfDirty = true;
              wfRenderGraph();
            } else { toast("这条连线已存在", "warn"); }
          }
          wfUpdateConnectButton();
          const hint = $("#wf-mode-note"); if (hint) hint.textContent = "连线模式开启：依次点击起点和终点节点；Esc 退出。";
        }
        return;
      }
      state.wfSelectedNode = id; state.wfSelectedEdge = null;
      wfRenderNodeEditor(id);
      wfSetStatus(`选中节点：${node.data("label")}`);
    });
    cy.on("tap", "edge", (event) => {
      if (state.wfConnectMode) return;
      state.wfSelectedEdge = event.target.id(); state.wfSelectedNode = null;
      $("#wf-node-editor-body").innerHTML = `<div class="hint">已选中连线 <b class="mono">${esc(state.wfSelectedEdge)}</b>。点击左侧「删除选中连线」可移除。</div>`;
      wfSetStatus("选中一条连线");
    });
    cy.on("tap", (event) => {
      if (event.target !== cy) return;
      state.wfSelectedNode = null; state.wfSelectedEdge = null;
      $("#wf-node-editor-body").innerHTML = `<div class="empty">选择一个节点</div>`;
    });
    cy.on("dragfree", "node", () => { wfSyncDraftFromGraph(); state.wfDirty = true; wfSetStatus("布局已修改（未保存）"); });
    state.wfCy = cy;
    return cy;
  }

  function wfSyncDraftFromGraph() {
    const cy = state.wfCy;
    if (!cy || !state.wfDraft) return;
    const nodes = cy.nodes().map((n) => {
      const p = n.position();
      return {id: n.id(), type: n.data("type"), label: n.data("label"), x: p.x, y: p.y, params: n.data("params") || {}};
    });
    const edges = cy.edges().map((e) => ({from: e.data("from"), to: e.data("to")}));
    state.wfDraft.definition = {nodes, edges};
  }

  function wfRenderGraph(options = {}) {
    const cy = wfEnsureCy();
    if (!cy || !state.wfDraft) return;
    cy.elements().remove();
    const def = state.wfDraft.definition || {nodes: [], edges: []};
    const nodes = (def.nodes || []).map((n) => ({
      group: "nodes",
      data: {id: n.id, label: n.label || wfNodeKindLabel(n.type), type: n.type, color: WF_NODE_COLORS[n.type] || "#5d7884", params: n.params || {}},
      position: {x: Number(n.x) || 80, y: Number(n.y) || 80},
    }));
    const edges = (def.edges || []).map((e) => ({
      group: "edges", data: {id: `e:${e.from}->${e.to}`, source: e.from, target: e.to, from: e.from, to: e.to},
    }));
    cy.add([...nodes, ...edges]);
    cy.resize();
    if (options.fit) cy.fit(undefined, 30);
  }

  function wfAddNode(kind) {
    if (!state.wfDraft) state.wfDraft = {name: $("#wf-name")?.value.trim() || "新流程", description: "", definition: {nodes: [], edges: []}};
    wfSyncDraftFromGraph();
    const def = state.wfDraft.definition;
    const cy = state.wfCy;
    const id = `n${Date.now().toString(36)}${Math.floor(Math.random() * 90 + 10)}`;
    const extent = cy ? cy.extent() : {x1: 0, y1: 0, x2: 800, y2: 450};
    const baseX = (extent.x1 + extent.x2) / 2 || 320; const baseY = (extent.y1 + extent.y2) / 2 || 200;
    const offset = (def.nodes.length % 6) * 28;
    const node = {id, type: kind, label: wfNodeKindLabel(kind), x: baseX - 70 + offset, y: baseY - 24 + offset, params: wfNodeDefaultParams(kind)};
    def.nodes.push(node);
    state.wfDirty = true;
    state.wfSelectedNode = id; state.wfSelectedEdge = null;
    wfRenderGraph();
    wfRenderNodeEditor(id);
    wfSetStatus(`已添加节点：${node.label}`);
  }

  function wfUpdateConnectButton() {
    const btn = $("#wf-connect-mode");
    if (!btn) return;
    btn.classList.toggle("active", state.wfConnectMode);
    btn.textContent = state.wfConnectMode ? "连线模式：开（再次点击退出）" : "连线模式：关";
  }

  function wfRenderNodeEditor(id) {
    const body = $("#wf-node-editor-body");
    if (!body) return;
    const cy = state.wfCy;
    const node = cy?.$id(id);
    if (!node || !node.length) { body.innerHTML = `<div class="empty">选择一个节点</div>`; return; }
    const data = node.data();
    const params = data.params || {};
    const kind = data.type;
    const field = (label, id, value, type = "text", extra = "") => `<div class="field"><label for="${id}">${esc(label)}</label><input id="${id}" class="control mono" type="${type}" value="${esc(value ?? "")}" ${extra}></div>`;
    let fields = "";
    if (kind === "data.load") {
      const options = `<option value="">使用运行参数中的数据集</option>` + state.mlDatasets.map((d) => `<option value="${esc(d.id)}" ${params.dataset_id === d.id ? "selected" : ""}>${esc(d.name)} · ${esc(d.row_count)} 行</option>`).join("");
      fields = `<div class="field"><label for="wf-ed-dataset">数据集（留空则用运行栏选择）</label><select id="wf-ed-dataset" class="control">${options}</select></div>${field("目标列（留空按默认）", "wf-ed-target", params.target || "")}`;
    } else if (kind === "data.split") {
      fields = `<div class="form-row"><div class="field"><label for="wf-ed-train">训练比例</label><input id="wf-ed-train" class="control mono" type="number" step="0.05" min="0.05" max="0.9" value="${esc(params.train ?? 0.7)}"></div><div class="field"><label for="wf-ed-val">验证比例</label><input id="wf-ed-val" class="control mono" type="number" step="0.05" min="0.05" max="0.9" value="${esc(params.val ?? 0.15)}"></div></div>
        <div class="form-row"><div class="field"><label for="wf-ed-test">测试比例</label><input id="wf-ed-test" class="control mono" type="number" step="0.05" min="0.05" max="0.9" value="${esc(params.test ?? 0.15)}"></div><div class="field"><label for="wf-ed-seed">seed</label><input id="wf-ed-seed" class="control mono" type="number" value="${esc(params.seed ?? 42)}"></div></div>
        <div class="field"><label for="wf-ed-order">顺序</label><select id="wf-ed-order" class="control"><option value="chronological" ${params.order !== "random" ? "selected" : ""}>按时间顺序</option><option value="random" ${params.order === "random" ? "selected" : ""}>随机打乱</option></select></div>`;
    } else if (kind === "model.train") {
      const mk = params.model_kind || "mlp";
      fields = `<div class="field"><label for="wf-ed-model-kind">模型</label><select id="wf-ed-model-kind" class="control">
          <option value="mlp" ${mk === "mlp" ? "selected" : ""}>MLP 神经网络（candle）</option>
          <option value="ridge" ${mk === "ridge" ? "selected" : ""}>Ridge 岭回归（smartcore）</option>
          <option value="random_forest" ${mk === "random_forest" ? "selected" : ""}>随机森林（smartcore）</option></select></div>
        ${field("模型名称（注册表按它分组）", "wf-ed-model-name", params.model_name || "")}
        ${field("目标列（留空按上游/默认）", "wf-ed-target", params.target || "")}
        <div class="form-row">${field("epochs（MLP）", "wf-ed-epochs", params.epochs ?? "", "number", 'min="5" max="1000"')}${field("学习率（MLP）", "wf-ed-lr", params.learning_rate ?? "", "number", 'step="0.0005"')}</div>
        <div class="form-row">${field("隐藏层 如 24,12", "wf-ed-layers", Array.isArray(params.hidden_layers) ? params.hidden_layers.join(",") : "")}${field("L2", "wf-ed-l2", params.l2 ?? "", "number", 'step="0.0001"')}</div>
        <div class="form-row">${field("alpha（Ridge）", "wf-ed-alpha", params.alpha ?? "", "number", 'step="0.1"')}${field("树数量（RF）", "wf-ed-trees", params.n_trees ?? "", "number", 'min="1" max="300"')}</div>
        ${field("最大深度（RF，留空自动）", "wf-ed-depth", params.max_depth ?? "", "number", 'min="1" max="64"')}`;
    } else if (kind === "model.evaluate") {
      fields = `${field("指定 run_id（可选，留空用上游模型）", "wf-ed-run-id", params.run_id || "")}<p class="hint">输出 train / val / test 指标与置换重要性前 5。</p>`;
    } else if (kind === "control.gate") {
      fields = `<div class="form-row">${field("最大 RMSE（≤）", "wf-ed-max-rmse", params.max_rmse ?? "", "number", 'step="0.01" min="0"')}${field("最小 R²（≥）", "wf-ed-min-r2", params.min_r2 ?? "", "number", 'step="0.01"')}</div><p class="hint">不满足阈值则节点失败并终止流程（不会注册下游模型）。</p>`;
    } else if (kind === "model.register") {
      fields = `${field("指定 run_id（可选，留空用上游模型）", "wf-ed-run-id", params.run_id || "")}<p class="hint">将成功模型晋级为该 model_name 的冠军；旧冠军自动归档。</p>`;
    } else if (kind === "audit.log") {
      fields = `<div class="field"><label for="wf-ed-message">审计消息</label><textarea id="wf-ed-message" class="control" rows="3">${esc(params.message || "")}</textarea></div>`;
    }
    body.innerHTML = `<div class="wf-node-title"><b>${esc(data.label)}</b><span class="ml-badge">${esc(wfNodeKindLabel(kind))}</span></div>
      <div class="hint" style="margin-bottom:8px">ID <span class="mono">${esc(id)}</span> · 类型 <span class="mono">${esc(kind)}</span></div>
      <div class="field"><label for="wf-ed-label">节点标签</label><input id="wf-ed-label" class="control" value="${esc(data.label)}" maxlength="60"></div>
      ${fields}
      <button class="btn primary" id="wf-ed-apply" type="button">应用修改</button>
      <span class="hint" id="wf-ed-status" style="display:block;margin-top:4px">修改后点击应用，再保存流程。</span>`;
  }

  function wfReadNodeEditorParams(kind) {
    const val = (id) => $(id)?.value;
    const num = (id, empty = null) => { const v = val(id); if (v === undefined || v === null || String(v).trim() === "") return empty; const n = Number(v); return Number.isFinite(n) ? n : empty; };
    if (kind === "data.load") {
      const p = {}; if (val("#wf-ed-dataset")) p.dataset_id = val("#wf-ed-dataset"); if (val("#wf-ed-target")?.trim()) p.target = val("#wf-ed-target").trim(); return p;
    }
    if (kind === "data.split") return {train: num("#wf-ed-train", 0.7), val: num("#wf-ed-val", 0.15), test: num("#wf-ed-test", 0.15), seed: num("#wf-ed-seed", 42), order: val("#wf-ed-order") || "chronological"};
    if (kind === "model.train") {
      const p = {model_kind: val("#wf-ed-model-kind") || "mlp"};
      if (val("#wf-ed-model-name")?.trim()) p.model_name = val("#wf-ed-model-name").trim();
      if (val("#wf-ed-target")?.trim()) p.target = val("#wf-ed-target").trim();
      const epochs = num("#wf-ed-epochs"); if (epochs != null) p.epochs = epochs;
      const lr = num("#wf-ed-lr"); if (lr != null) p.learning_rate = lr;
      const l2 = num("#wf-ed-l2"); if (l2 != null) p.l2 = l2;
      const layers = (val("#wf-ed-layers") || "").split(/[,\s]+/).map(Number).filter((n) => Number.isInteger(n) && n > 0); if (layers.length) p.hidden_layers = layers;
      const alpha = num("#wf-ed-alpha"); if (alpha != null) p.alpha = alpha;
      const trees = num("#wf-ed-trees"); if (trees != null) p.n_trees = trees;
      const depth = num("#wf-ed-depth"); if (depth != null) p.max_depth = depth;
      return p;
    }
    if (kind === "model.evaluate" || kind === "model.register") { const p = {}; if (val("#wf-ed-run-id")?.trim()) p.run_id = val("#wf-ed-run-id").trim(); return p; }
    if (kind === "control.gate") { const p = {}; const a = num("#wf-ed-max-rmse"); const b = num("#wf-ed-min-r2"); if (a != null) p.max_rmse = a; if (b != null) p.min_r2 = b; return p; }
    if (kind === "audit.log") return val("#wf-ed-message")?.trim() ? {message: val("#wf-ed-message").trim()} : {};
    return {};
  }

  function wfApplyNodeEditor() {
    const id = state.wfSelectedNode; const cy = state.wfCy; if (!id || !cy) return;
    const node = cy.$id(id); if (!node || !node.length) return;
    const kind = node.data("type");
    const label = ($("#wf-ed-label")?.value || "").trim() || wfNodeKindLabel(kind);
    const params = wfReadNodeEditorParams(kind);
    node.data("label", label);
    node.data("params", params);
    wfSyncDraftFromGraph();
    state.wfDirty = true;
    wfSetStatus(`节点已修改：${label}（未保存）`);
    const st = $("#wf-ed-status"); if (st) st.textContent = `已应用（${new Date().toLocaleTimeString()}）· 记得保存流程`;
  }

  function wfDeleteSelectedNode() {
    const cy = state.wfCy; const id = state.wfSelectedNode;
    if (!cy || !id) { toast("先在画布上选中一个节点", "warn"); return; }
    cy.$id(id).remove();
    state.wfSelectedNode = null; state.wfSelectedEdge = null;
    wfSyncDraftFromGraph(); state.wfDirty = true;
    $("#wf-node-editor-body").innerHTML = `<div class="empty">选择一个节点</div>`;
    wfSetStatus("节点已删除（未保存）");
  }
  function wfDeleteSelectedEdge() {
    const cy = state.wfCy; const id = state.wfSelectedEdge;
    if (!cy || !id) { toast("先在画布上选中一条连线", "warn"); return; }
    cy.$id(id).remove();
    state.wfSelectedEdge = null;
    wfSyncDraftFromGraph(); state.wfDirty = true;
    wfSetStatus("连线已删除（未保存）");
  }
  function wfAutoLayout() {
    const cy = state.wfCy; if (!cy) return;
    wfSyncDraftFromGraph();
    const layout = cy.layout({name: "breadthfirst", directed: true, padding: 26, spacingFactor: 1.15, avoidOverlap: true, animate: false});
    layout.run();
    wfSyncDraftFromGraph(); state.wfDirty = true;
    wfSetStatus("已自动排布（未保存）");
  }
  function wfToggleConnectMode() {
    state.wfConnectMode = !state.wfConnectMode; state.wfConnectFrom = null;
    state.wfCy?.nodes().removeClass("wf-connect-from");
    wfUpdateConnectButton();
    const hint = $("#wf-mode-note");
    if (hint) hint.textContent = state.wfConnectMode ? "连线模式开启：依次点击起点和终点节点建立有向边；按 Esc 退出。" : "打开连线模式后，依次点击起点节点和终点节点即可建立有向边；按 Esc 退出。";
  }

  function wfValidateLocal(def = state.wfDraft?.definition) {
    const errors = [];
    const nodes = Array.isArray(def?.nodes) ? def.nodes : [];
    const edges = Array.isArray(def?.edges) ? def.edges : [];
    if (!nodes.length) errors.push("流程至少需要 1 个节点");
    const ids = new Set();
    nodes.forEach((n) => { if (!n.id || ids.has(n.id)) errors.push(`节点 ID 重复或为空：${n.id || "?"}`); ids.add(n.id); });
    if (!nodes.some((n) => n.type === "data.load")) errors.push("缺少 data.load 数据加载节点");
    const indeg = new Map(nodes.map((n) => [n.id, 0])); const adj = new Map(nodes.map((n) => [n.id, []]));
    edges.forEach((e) => {
      if (!ids.has(e.from) || !ids.has(e.to)) { errors.push(`连线端点不存在：${e.from} → ${e.to}`); return; }
      adj.get(e.from).push(e.to); indeg.set(e.to, indeg.get(e.to) + 1);
    });
    const q = [...indeg.entries()].filter(([, d]) => d === 0).map(([id]) => id); const order = [];
    while (q.length) { const id = q.shift(); order.push(id); for (const to of adj.get(id) || []) { indeg.set(to, indeg.get(to) - 1); if (indeg.get(to) === 0) q.push(to); } }
    if (order.length !== nodes.length) errors.push("流程图中存在环，无法按拓扑序执行");
    return {ok: !errors.length, errors, order};
  }

  async function wfSaveWorkflow(silent = false) {
    if (!hasRole("operator")) { toast("需要操作员账号才能保存流程", "warn"); return null; }
    if (!state.wfDraft) return null;
    wfSyncDraftFromGraph();
    const name = ($("#wf-name")?.value || "").trim();
    if (!name) { toast("请填写流程名称", "warn"); return null; }
    const local = wfValidateLocal();
    if (!local.ok) { toast(`DAG 校验失败：${local.errors[0]}`, "error"); wfSetStatus(`校验失败：${local.errors[0]}`); return null; }
    const body = {name, description: ($("#wf-desc")?.value || "").trim(), definition: state.wfDraft.definition};
    const method = state.workflowId ? "PUT" : "POST";
    const path = state.workflowId ? `/api/v1/workflows/${encodeURIComponent(state.workflowId)}` : "/api/v1/workflows";
    const wf = await api(path, {method, body: JSON.stringify(body)});
    state.workflowId = wf.id;
    state.wfDraft = {name: wf.name, description: wf.description || "", definition: wf.definition || state.wfDraft.definition};
    state.wfDirty = false;
    await loadWorkflows({quiet: true});
    const sel = $("#wf-select"); if (sel) sel.value = wf.id;
    wfSetStatus(`已保存：${wf.name} · v${wf.version} · ${wf.node_count} 节点 / ${wf.edge_count} 连线`);
    if (!silent) toast(`流程已保存 v${wf.version}`);
    return wf;
  }

  async function wfDeleteWorkflow() {
    if (!state.workflowId) { toast("当前是未保存草稿，无需删除", "info"); return; }
    if (!hasRole("operator")) { toast("需要操作员账号才能删除流程", "warn"); return; }
    try {
      await api(`/api/v1/workflows/${encodeURIComponent(state.workflowId)}`, {method: "DELETE"});
      toast("流程已删除（历史运行记录保留）");
      state.workflowId = null; state.wfDraft = null; state.wfRun = null; state.wfRunId = null;
      await loadWorkflows();
      ensureWorkflowLoaded();
      $("#wf-run-result").innerHTML = `<div class="empty">还没有运行记录</div>`;
    } catch (error) { toast(error.message, "error"); }
  }

  async function wfRunWorkflow() {
    if (!hasRole("operator")) { toast("需要操作员账号才能运行流程", "warn"); return; }
    if (state.wfBusy) return;
    const datasetId = $("#wf-run-dataset")?.value;
    if (!datasetId) { toast("先选择一个运行数据集（ML 数据集）", "warn"); return; }
    state.wfBusy = true;
    const btn = $("#wf-run"); if (btn) btn.disabled = true;
    try {
      const wf = await wfSaveWorkflow(true);
      if (!wf) return;
      const body = {dataset_id: datasetId};
      const target = $("#wf-run-target")?.value.trim(); if (target) body.target = target;
      const res = await api(`/api/v1/workflows/${encodeURIComponent(wf.id)}/run`, {method: "POST", body: JSON.stringify(body)});
      const run = res.run || res;
      state.wfRunId = run.id; state.wfRun = run;
      renderWorkflowRun();
      toast(`流程运行已排队：${wf.name}`);
      pollWorkflowRun(run.id);
    } catch (error) { toast(error.message, "error"); }
    finally { state.wfBusy = false; if (btn) btn.disabled = false; }
  }

  function workflowNodeOutputSummary(node) {
    const out = node.output || {};
    if (node.status === "failed") return `<span style="color:#a62b2b">${esc(node.error || "失败")}</span>`;
    switch (node.type) {
      case "data.load": return `数据集 ${esc(out.name || out.dataset_id || "—")} · <b>${esc(out.rows ?? "—")}</b> 行 · 目标 <b>${esc(out.target || "—")}</b> · 特征 ${esc((out.features || []).length)} 列`;
      case "data.split": return `train <b>${esc(out.n_train)}</b> / val <b>${esc(out.n_val)}</b> / test <b>${esc(out.n_test)}</b> · 完整 ${esc(out.n_complete)} 行 · ${esc(out.order)} seed ${esc(out.seed)}`;
      case "model.train": return `run <b>${esc(out.run_id)}</b> · ${esc(mlModelLabel(out.model_kind))} → ${esc(out.target)} · test RMSE <b>${fmt(out.test_metrics?.rmse, 4)}</b> · R² ${fmt(out.test_metrics?.r2, 4)}`;
      case "model.evaluate": return `run ${esc(out.run_id)} · test RMSE <b>${fmt(out.metrics?.test?.rmse, 4)}</b> · R² ${fmt(out.metrics?.test?.r2, 4)} · MAE ${fmt(out.metrics?.test?.mae, 4)}`;
      case "control.gate": return out.passed ? `门禁通过 · ${esc((out.checks || []).map((c) => `${c.metric} ${c.op || ""} ${c.threshold ?? ""}`).join(" & "))}` : `门禁未通过 · ${esc(JSON.stringify(out.checks || []))}`;
      case "model.register": return `${esc(out.model_name)} → <b>${esc(ML_STATUS_LABELS[out.stage] || out.stage)}</b> · run ${esc(out.run_id)}`;
      case "audit.log": return esc(out.message || "已记录审计");
      default: return esc(JSON.stringify(out).slice(0, 160));
    }
  }

  function renderWorkflowRun() {
    const el = $("#wf-run-result");
    if (!el) return;
    const run = state.wfRun;
    if (!run) { el.innerHTML = `<div class="empty">还没有运行记录</div>`; return; }
    const nodes = Array.isArray(run.nodes) ? run.nodes : [];
    const ok = run.status === "succeeded";
    const running = ["queued", "running"].includes(run.status);
    const steps = nodes.length ? nodes.map((n, i) => `<div class="wf-step ${esc(n.status)}">
      <span class="idx">${i + 1}</span>
      <span class="name"><b>${esc(n.label || n.node_id)}</b><small>${esc(n.type)} · ${esc(n.node_id)}</small></span>
      <span class="out">${workflowNodeOutputSummary(n)}</span>
      <span class="st">${esc(n.status === "succeeded" ? "完成" : n.status === "failed" ? "失败" : n.status)}</span>
    </div>`).join("") : running ? `<div class="ml-note">流程 ${esc(ML_STATUS_LABELS[run.status] || run.status)}，等待节点执行…</div>` : `<div class="wf-empty">没有节点输出</div>`;
    const result = run.result || null;
    const resultHtml = result ? `<div class="ml-json">${esc(JSON.stringify(result, null, 2))}</div>` : "";
    el.innerHTML = `<div class="wf-run-head">
        <div><h4>运行结果 · ${esc(run.workflow_name || "流程")}</h4><div class="mono">${esc(run.id)} · 创建 ${esc(mlTime(run.created_at))} · 完成 ${esc(mlTime(run.finished_at))}</div></div>
        <div class="ml-badges"><span class="ml-badge ${ok ? "good" : run.status === "failed" ? "bad" : "warn"}">${esc(ML_STATUS_LABELS[run.status] || run.status)}</span>${result?.last_run_id ? `<button class="btn ghost" type="button" data-ml-open-run="${esc(result.last_run_id)}">查看训练模型 →</button>` : ""}</div>
      </div>
      ${run.error ? `<div class="ml-note" style="border-color:#f0c4c4;background:#fdf3f3;color:#8d2c2c"><b>流程失败：</b>${esc(run.error)}</div>` : ""}
      <div class="wf-steps">${steps}</div>${resultHtml}`;
  }

  async function pollWorkflowRun(id) {
    if (!id) return;
    try {
      const run = await api(`/api/v1/workflow-runs/${encodeURIComponent(id)}`);
      if (state.wfRunId && state.wfRunId !== id) return;
      state.wfRun = run;
      renderWorkflowRun();
      if (["queued", "running"].includes(run.status)) {
        setTimeout(() => pollWorkflowRun(id), 900);
      } else {
        if (run.status === "succeeded") toast(`流程运行完成：${run.workflow_name}`);
        else if (run.status === "failed") toast(`流程运行失败：${run.error || "节点失败"}`, "error");
        loadMlRuns({quiet: true}).catch(() => {});
        loadWorkflowRuns().catch(() => {});
        renderMlKpis();
      }
    } catch (error) {
      if (state.wfRunId === id) { toast(error.message, "error"); }
    }
  }

  async function loadWorkflowRuns() {
    const payload = await api("/api/v1/workflow-runs?limit=20");
    state.wfRuns = Array.isArray(payload.items) ? payload.items : [];
    renderWorkflowRuns();
  }
  function renderWorkflowRuns() {
    const el = $("#wf-run-list");
    if (!el) return;
    const runs = (state.wfRuns || []).filter((r) => !state.workflowId || r.workflow_id === state.workflowId || r.id === state.wfRunId).slice(0, 8);
    if (!runs.length) { el.innerHTML = ""; return; }
    el.innerHTML = runs.map((r) => `<div class="wf-run-item ${r.id === state.wfRunId ? "active" : ""}" data-wf-run="${esc(r.id)}">
      <span><b>${esc(r.workflow_name || "流程")}</b> <span class="mono">${esc(r.id)}</span></span>
      <span class="mono">${esc(ML_STATUS_LABELS[r.status] || r.status)} · ${esc(mlTime(r.created_at))}</span>
    </div>`).join("");
  }
  async function wfSelectRun(id) {
    try {
      const run = await api(`/api/v1/workflow-runs/${encodeURIComponent(id)}`);
      state.wfRunId = run.id; state.wfRun = run;
      renderWorkflowRun(); renderWorkflowRuns();
      if (["queued", "running"].includes(run.status)) pollWorkflowRun(run.id);
    } catch (error) { toast(error.message, "error"); }
  }

  function bindMlEvents() {
    const on = (selector, event, handler) => { const el = $(selector); if (el) el.addEventListener(event, handler); };
    // datasets
    on("#ml-ds-source", "change", updateMlDatasetCreateUI);
    on("#ml-ds-create", "click", createMlDataset);
    on("#ml-ds-file", "change", (event) => {
      const file = event.target.files?.[0]; if (!file) return;
      const reader = new FileReader();
      reader.onload = () => { const ta = $("#ml-ds-csv"); if (ta) ta.value = String(reader.result || ""); toast(`已读取 ${file.name}`); };
      reader.onerror = () => toast("读取 CSV 文件失败", "error");
      reader.readAsText(file);
    });
    $("#ml-dataset-list")?.addEventListener("click", (event) => {
      const item = event.target.closest("[data-ml-dataset]"); if (item) selectMlDataset(item.dataset.mlDataset).catch((error) => toast(error.message, "error"));
    });
    $("#ml-dataset-detail")?.addEventListener("click", (event) => {
      const use = event.target.closest("[data-ml-use-dataset]"); if (use) switchMlSub("train");
    });
    on("#ml-split-target", "change", () => refreshFeaturesForTarget("#ml-split-target", "#ml-split-features"));
    on("#ml-split-all", "click", () => { const wrap = $("#ml-split-features"); if (wrap) $$("input[data-ml-feature]", wrap).forEach((i) => { i.checked = true; }); });
    on("#ml-split-none", "click", () => { const wrap = $("#ml-split-features"); if (wrap) $$("input[data-ml-feature]", wrap).forEach((i) => { i.checked = false; }); });
    on("#ml-split-preview-btn", "click", previewMlSplit);
    on("#ml-split-to-train", "click", bringSplitToTrain);
    // train
    on("#ml-train-dataset", "change", async (event) => {
      const id = event.target.value; if (!id) return;
      state.mlTrainDatasetId = id;
      try {
        if (state.mlDatasetDetail?.id !== id) {
          // reuse dataset detail fetch without changing split preview
          const detail = await api(`/api/v1/ml/datasets/${encodeURIComponent(id)}`);
          const prevId = state.mlDatasetId; state.mlDatasetId = id; state.mlDatasetDetail = detail; renderMlDatasetDetail(); renderMlDatasetList();
          applyDatasetToForms(detail, {keepSplitPreview: true});
          void prevId;
        } else {
          applyDatasetToForms(state.mlDatasetDetail, {keepSplitPreview: true});
        }
      } catch (error) { toast(error.message, "error"); }
    });
    on("#ml-train-target", "change", () => refreshFeaturesForTarget("#ml-train-target", "#ml-train-features"));
    on("#ml-train-model", "change", updateMlTrainParamsVisibility);
    on("#ml-train-device", "change", mlUpdateTrainDeviceHint);
    on("#ml-train-all", "click", () => { const wrap = $("#ml-train-features"); if (wrap) $$("input[data-ml-feature]", wrap).forEach((i) => { i.checked = true; }); });
    on("#ml-train-none", "click", () => { const wrap = $("#ml-train-features"); if (wrap) $$("input[data-ml-feature]", wrap).forEach((i) => { i.checked = false; }); });
    on("#ml-train-model-name", "input", (event) => { event.target.dataset.touched = "1"; });
    on("#ml-train-start", "click", startMlTraining);
    $("#ml-run-list")?.addEventListener("click", (event) => {
      const item = event.target.closest("[data-ml-run]"); if (item) selectMlRun(item.dataset.mlRun).catch((error) => toast(error.message, "error"));
    });
    $("#ml-run-detail")?.addEventListener("click", (event) => {
      const btn = event.target.closest("[data-ml-promote]"); if (btn) promoteMlRun(btn.dataset.mlPromote);
    });
    // registry
    $("#ml-registry-list")?.addEventListener("click", (event) => {
      const promote = event.target.closest("[data-ml-promote]");
      if (promote) { event.stopPropagation(); promoteMlRun(promote.dataset.mlPromote); return; }
      const row = event.target.closest("[data-ml-open-run]"); if (row) { selectMlRun(row.dataset.mlOpenRun).then(() => switchMlSub("train")).catch((error) => toast(error.message, "error")); }
    });
    $("#ml-champion-card")?.addEventListener("click", (event) => {
      const btn = event.target.closest("[data-ml-open-run]"); if (btn) selectMlRun(btn.dataset.mlOpenRun).then(() => switchMlSub("train")).catch((error) => toast(error.message, "error"));
    });
    on("#ml-predict-run", "change", (event) => { state.mlPredictRunId = event.target.value; $("#ml-predict-result")?.classList.add("hidden"); fillMlPredictExample(event.target.value).catch(() => {}); });
    on("#ml-predict-run-btn", "click", runMlPredict);
    // workflow
    on("#wf-template", "change", () => {
      const tpl = (state.mlTemplates?.templates || []).find((t) => t.id === $("#wf-template").value);
      if (tpl && confirm("载入模板会替换当前画布内容（未保存修改将丢失），继续？")) wfApplyTemplate(tpl);
    });
    on("#wf-load-template", "click", () => {
      const tpl = (state.mlTemplates?.templates || []).find((t) => t.id === $("#wf-template").value) || state.mlTemplates?.templates?.[0];
      if (tpl) wfApplyTemplate(tpl);
    });
    on("#wf-select", "change", (event) => wfSelectWorkflow(event.target.value));
    on("#wf-new", "click", wfNewDraft);
    on("#wf-save", "click", () => wfSaveWorkflow(false).catch((error) => toast(error.message, "error")));
    on("#wf-delete", "click", wfDeleteWorkflow);
    on("#wf-validate", "click", () => {
      wfSyncDraftFromGraph();
      const res = wfValidateLocal();
      if (res.ok) { toast(`DAG 校验通过：${res.order.length} 个节点，拓扑序有效`); wfSetStatus(`DAG 校验通过 · 拓扑序 ${res.order.length} 节点`); }
      else { toast(`DAG 校验失败：${res.errors[0]}`, "error"); wfSetStatus(`DAG 校验失败：${res.errors[0]}`); }
    });
    on("#wf-run", "click", wfRunWorkflow);
    on("#wf-connect-mode", "click", wfToggleConnectMode);
    on("#wf-layout-btn", "click", wfAutoLayout);
    on("#wf-delete-node", "click", wfDeleteSelectedNode);
    on("#wf-delete-edge", "click", wfDeleteSelectedEdge);
    $("#wf-palette-list")?.addEventListener("click", (event) => {
      const btn = event.target.closest("[data-wf-add]"); if (btn) wfAddNode(btn.dataset.wfAdd);
    });
    $("#wf-node-editor-body")?.addEventListener("click", (event) => {
      if (event.target.closest("#wf-ed-apply")) wfApplyNodeEditor();
    });
    $("#wf-run-list")?.addEventListener("click", (event) => {
      const item = event.target.closest("[data-wf-run]"); if (item) wfSelectRun(item.dataset.wfRun);
    });
    $("#wf-run-result")?.addEventListener("click", (event) => {
      const btn = event.target.closest("[data-ml-open-run]"); if (btn) selectMlRun(btn.dataset.mlOpenRun).then(() => switchMlSub("train")).catch((error) => toast(error.message, "error"));
    });
    document.addEventListener("keydown", (event) => {
      if (event.key === "Escape" && state.wfConnectMode) { state.wfConnectMode = false; state.wfConnectFrom = null; state.wfCy?.nodes().removeClass("wf-connect-from"); wfUpdateConnectButton(); }
    });
    updateMlDatasetCreateUI();
    updateMlTrainParamsVisibility();
  }


  async function init() {
    bindEvents();
    bindGlobalTools();
    await checkAuth();
    if (hasRole("viewer")) loadAiStatus();
    state.topologies = readTopologyLibrary();
    renderTopologyLibrary();
    renderScenarios();
    state.name = nowName();
    $("#gw-write").addEventListener("click", writeIndustrial);
    $("#field-policy-save").addEventListener("click", saveFieldPolicy);
    $("#field-estop").addEventListener("click", () => fieldSafetyAction("emergency_stop"));
    $("#field-clear-estop").addEventListener("click", () => fieldSafetyAction("clear_emergency_stop"));
    const assetEsdTrip = $("#asset-esd-trip");
    if (assetEsdTrip) assetEsdTrip.addEventListener("click", () => assetEsdAction("trip"));
    const assetEsdReset = $("#asset-esd-reset");
    if (assetEsdReset) assetEsdReset.addEventListener("click", () => assetEsdAction("reset"));
    const assetOrderForm = $("#asset-order-form");
    if (assetOrderForm) assetOrderForm.addEventListener("submit", (event) => {
      event.preventDefault();
      createAssetOrder();
    });
    $("#ai-explain").addEventListener("click", explainExperiment);
    const aiProbeButton = $("#ai-probe-model");
    if (aiProbeButton) aiProbeButton.addEventListener("click", probeAiModels);
    $("#gw-point").addEventListener("change", renderIndustrial);
    $("#ai-start").addEventListener("click", startAiCycle);
    $("#ai-plan-refresh").addEventListener("click", () => loadAiPlanPreview({force: true}));
    $("#mpc-solve").addEventListener("click", solveMpc);
    $("#mpc-pareto").addEventListener("click", solveMpcPareto);
    $("#autolab-run").addEventListener("click", runAutolab);
    $("#knowledge-backfill").addEventListener("click", backfillKnowledge);
    $("#knowledge-refresh").addEventListener("click", loadKnowledge);
    $("#field-pending").addEventListener("click", (event) => {
      const confirm = event.target.closest("[data-field-confirm]");
      if (confirm) { decideFieldPending(confirm.dataset.fieldConfirm, true); return; }
      const reject = event.target.closest("[data-field-reject]");
      if (reject) { decideFieldPending(reject.dataset.fieldReject, false); }
    });
    $("#asset-list").addEventListener("click", (event) => {
      const button = event.target.closest("[data-asset-action]");
      if (!button || button.disabled) return;
      assetAction(button.dataset.assetId, button.dataset.assetAction);
    });
    $("#asset-orders").addEventListener("click", (event) => {
      const start = event.target.closest("[data-order-start]");
      if (start) { if (!start.disabled) orderAction(start.dataset.orderStart, "start"); return; }
      const cancel = event.target.closest("[data-order-cancel]");
      if (cancel) { if (!cancel.disabled) orderAction(cancel.dataset.orderCancel, "cancel"); return; }
      const complete = event.target.closest("[data-order-complete]");
      if (complete) { if (!complete.disabled) orderAction(complete.dataset.orderComplete, "complete"); }
    });
    $("#spare-parts").addEventListener("click", (event) => {
      const button = event.target.closest("[data-spare-adjust]");
      if (!button || button.disabled) return;
      adjustSpareAction(button.dataset.spareId, Number(button.dataset.spareAdjust));
    });
    $("#ai-cycles").addEventListener("input", updateAiStartLabel);
    $("#ai-cycle-list").addEventListener("click", (event) => {
      const item = event.target.closest("[data-ai-cycle]");
      if (item) selectAiCycle(item.dataset.aiCycle);
    });
    $("#ai-detail").addEventListener("click", (event) => {
      const stepBtn = event.target.closest("[data-ai-step]");
      if (stepBtn) {
        const total = Math.max(1, Number(state.aiDetail?.cycles_completed) || 0);
        state.aiViewCycle = Math.min(total, Math.max(1, (Number(state.aiViewCycle) || total) + Number(stepBtn.dataset.aiStep)));
        state.aiFollowLatest = state.aiViewCycle >= total;
        renderAiDetail();
        return;
      }
      if (event.target.closest("[data-ai-latest]")) {
        state.aiFollowLatest = true;
        state.aiViewCycle = Math.max(1, Number(state.aiDetail?.cycles_completed) || 1);
        renderAiDetail();
      }
    });
    $("#ai-detail").addEventListener("change", (event) => {
      if (event.target.id === "ai-cycle-select") {
        state.aiViewCycle = Number(event.target.value) || 1;
        state.aiFollowLatest = false;
        renderAiDetail();
      }
    });
    const estScenario = $("#est-scenario");
    if (estScenario) {
      estScenario.addEventListener("change", updateEstScenarioUI);
      updateEstScenarioUI();
    }
    $("#est-run").addEventListener("click", runEstimation);
    $("#est-list").addEventListener("click", (event) => {
      const item = event.target.closest("[data-est-run]");
      if (item) selectEstRun(item.dataset.estRun);
    });
    $("#est-detail").addEventListener("change", (event) => {
      if (event.target.id === "est-chart-key") {
        state.estChartKey = event.target.value;
        renderEstChart();
      }
    });
    $("#est-verify-loop").addEventListener("click", runEstimationLoop);
    $("#est-loop-result").addEventListener("click", (event) => {
      const button = event.target.closest("[data-open-ai-cycle]");
      if (!button) return;
      const id = button.dataset.openAiCycle;
      state.aiCycleId = id;
      state.aiDetail = null;
      state.aiDetailId = null;
      state.aiViewCycle = null;
      state.aiFollowLatest = true;
      switchTab("ai");
      loadAiDetail(id);
    });
    $("#ds-public").addEventListener("click", fillPublicDataset);
    $("#ds-sample").addEventListener("click", fillSampleDataset);
    $("#ds-import").addEventListener("click", importDataset);
    $("#cal-dataset")?.addEventListener("change", () => renderCalDatasetNote());
    $("#ds-list").addEventListener("click", (event) => {
      const item = event.target.closest("[data-dataset]");
      if (item) selectDataset(item.dataset.dataset);
    });
    $("#bench-list").addEventListener("toggle", (event) => {
      const card = event.target.closest?.("details[data-bench-id]");
      if (card) state.benchOpen = card.open ? card.dataset.benchId : null;
    }, true);
    $("#cal-create").addEventListener("click", () => submitCalibration(false));
    $("#cal-auto").addEventListener("click", () => submitCalibration(true));
    $("#cal-list").addEventListener("click", (event) => {
      const item = event.target.closest("[data-cal-job]");
      if (item) selectCalJob(item.dataset.calJob);
    });
    $("#cal-detail").addEventListener("click", (event) => {
      const cancel = event.target.closest("[data-cal-cancel]");
      if (cancel) cancelCalJob(cancel.dataset.calCancel);
    });
    let initialTab = "run";
    try { initialTab = location.hash.replace("#", "") || sessionStorage.getItem("aquapilot-tab") || "run"; } catch (_) { initialTab = location.hash.replace("#", "") || "run"; }
    // Public presets must load before the first tab render: an unauthenticated
    // or invalid-token visit still gets the full shell shell instead of a
    // half-booted "连接中" screen while the auth banner explains the lock.
    await loadPresets();
    switchTab(initialTab, {keepHash: true, keepScroll: true});
    state.booted = true;
    if (state.tab === "industrial") { switchIndSub(state.indSub); loadIndustrial(); }
    if (state.tab === "studies") renderStudyBase();
    if (state.tab === "ai") {
      switchAiSub(state.aiSub, { keepScroll: true });
      loadAiCycles();
      loadAiPlanPreview({force: true});
    }
    if (state.tab === "est") loadEstimationTab();
    if (state.tab === "bench") loadBenchTab();
    if (state.tab === "ml") loadMlTab({ quiet: false });
    pollHealth();
    refreshQueue();
    refreshStudies();
    setInterval(pollHealth, 8000);
    setInterval(refreshQueue, 12000);
    setInterval(refreshStudies, 12000);
    setInterval(() => loadIndustrial(), 10000);
    setInterval(() => { if (state.tab === "ai" && hasRole("viewer")) loadAiCycles({quiet: true}); }, 10000);
    setInterval(() => { if (state.tab === "est" && hasRole("viewer")) loadEstimationRuns({quiet: true}); }, 12000);
    setInterval(() => { if (state.tab === "bench" && hasRole("viewer")) loadCalJobs({quiet: true}); }, 12000);
    setInterval(() => { if (state.tab === "ml" && hasRole("viewer")) { loadMlRuns({quiet: true}).catch(() => {}); loadWorkflows({quiet: true}).catch(() => {}); } }, 9000);
    setInterval(() => refreshRole({announce: true}), 60000);
  }

  // Read-only-ish live bridge for the 3D data-binding layer. It reuses the
  // console's own render/selection paths so 3D interactions edit the same state.
  function bridgeSelect(sel, options = {}) {
    if (!sel) return;
    if (options.tab && state.tab !== options.tab) switchTab(options.tab);
    state.selected = sel;
    renderFlow();
    renderInspector();
    renderStageChips();
    if (options.scroll) {
      requestAnimationFrame(() => $("#inspector")?.scrollIntoView({behavior: "smooth", block: "center"}));
    }
  }
  function bridgeEdit(sel) {
    bridgeSelect(sel, {tab: "topology", scroll: true});
  }
  function bridgePick(kind, index = 0) {
    if (isTopologyModel(state.model)) {
      const topology = getTopology();
      const units = Array.isArray(topology?.units) ? topology.units : [];
      const reactorTypes = ["aerobic", "anoxic", "anaerobic", "reactor"];
      let target = null;
      if (kind === "reactor") target = units.filter((unit) => reactorTypes.includes(unit.type || "reactor"))[index];
      else if (kind === "clarifier") target = units.find((unit) => unit.type === "clarifier");
      else if (kind === "influent") target = units.find((unit) => unit.type === "influent");
      else if (kind === "effluent") target = units.find((unit) => unit.type === "effluent");
      if (!target) target = units[index] || units[0];
      if (target) bridgeEdit({type: "unit", id: target.id});
      return Boolean(target);
    }
    const sel = kind === "reactor" ? {type: "reactor", index: Math.max(0, Number(index) || 0)}
      : kind === "clarifier" ? {type: "clarifier"}
      : kind === "influent" ? {type: "influent"}
      : kind === "effluent" ? {type: "effluent"}
      : null;
    if (sel) bridgeEdit(sel);
    return Boolean(sel);
  }
  window.__aquapilotBridge = {
    state,
    getPlant,
    getTopology,
    switchTab,
    select: bridgeSelect,
    edit: bridgeEdit,
    pick: bridgePick,
    refreshFlow: () => { renderFlow(); renderInspector(); renderStageChips(); },
  };

  init();
})();
