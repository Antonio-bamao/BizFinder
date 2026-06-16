export type BizFinderPlanId = "free" | "advanced" | "professional" | "business";

export type BizFinderCapabilities = {
  completeBusinessFields: boolean;
  pauseResume: boolean;
  csvTaskExport: boolean;
  xlsxExport: boolean;
  batchQueue: boolean;
  usageReports: boolean;
  auditLog: boolean;
};

export type BizFinderPlan = {
  id: BizFinderPlanId;
  tier: "FREE" | "PLUS" | "PRO" | "ULTRA";
  name: string;
  title: string;
  audience: string;
  sku: string | null;
  credits: number;
  priceCents: number;
  purchaseLabel: string;
  dailyLimit: number;
  taskLimit: number;
  batchGroupLimit: number;
  proxyLimit: number | null;
  deviceLimit: number;
  deviceExpansionLimit: number;
  recommended?: boolean;
  capabilities: BizFinderCapabilities;
  plannedCapabilities: Pick<BizFinderCapabilities, "batchQueue">;
  features: string[];
};

const coreCapabilities = {
  completeBusinessFields: true,
  pauseResume: true,
  csvTaskExport: true,
} as const;

export const BIZFINDER_PLANS: readonly BizFinderPlan[] = [
  {
    id: "free",
    tier: "FREE",
    name: "免费版",
    title: "FREE 免费版",
    audience: "验证一个小场景",
    sku: null,
    credits: 20,
    priceCents: 0,
    purchaseLabel: "注册赠送 20 额度",
    dailyLimit: 10,
    taskLimit: 20,
    batchGroupLimit: 0,
    proxyLimit: 0,
    deviceLimit: 1,
    deviceExpansionLimit: 1,
    capabilities: {
      ...coreCapabilities,
      xlsxExport: false,
      batchQueue: false,
      usageReports: false,
      auditLog: false,
    },
    plannedCapabilities: { batchQueue: false },
    features: [
      "注册一次性赠送 20 额度",
      "每天最多成功采集 10 条",
      "表格、地图、街景与完整商家字段",
      "暂停继续、断点续抓、失败不扣费",
      "当前任务 CSV 导出",
    ],
  },
  {
    id: "advanced",
    tier: "PLUS",
    name: "进阶版",
    title: "PLUS 进阶版",
    audience: "个人日常寻找客户",
    sku: "PLUS_200_299",
    credits: 200,
    priceCents: 29900,
    purchaseLabel: "¥299 / 200 额度",
    dailyLimit: 200,
    taskLimit: 200,
    batchGroupLimit: 0,
    proxyLimit: 1,
    deviceLimit: 1,
    deviceExpansionLimit: 1,
    capabilities: {
      ...coreCapabilities,
      xlsxExport: true,
      batchQueue: false,
      usageReports: false,
      auditLog: false,
    },
    plannedCapabilities: { batchQueue: false },
    features: [
      "包含免费版全部能力",
      "每天及单任务最多成功采集 200 条",
      "CSV、Excel、筛选与全部结果导出",
      "完整跨任务去重统计",
      "保存 1 个代理配置",
    ],
  },
  {
    id: "professional",
    tier: "PRO",
    name: "专业版",
    title: "PRO 专业版",
    audience: "多城市、多关键词获客",
    sku: "PRO_400_499",
    credits: 400,
    priceCents: 49900,
    purchaseLabel: "¥499 / 400 额度",
    dailyLimit: 500,
    taskLimit: 500,
    batchGroupLimit: 20,
    proxyLimit: 5,
    deviceLimit: 1,
    deviceExpansionLimit: 3,
    recommended: true,
    capabilities: {
      ...coreCapabilities,
      xlsxExport: true,
      batchQueue: false,
      usageReports: true,
      auditLog: false,
    },
    plannedCapabilities: { batchQueue: true },
    features: [
      "包含进阶版全部能力",
      "每天及单任务最多成功采集 500 条",
      "保存 5 个代理配置",
      "基础用量报表",
      "可申请付费扩容至 3 台设备",
    ],
  },
  {
    id: "business",
    tier: "ULTRA",
    name: "商业版",
    title: "ULTRA 商业版",
    audience: "工作室与长期高频采集",
    sku: "ULTRA_800_899",
    credits: 800,
    priceCents: 89900,
    purchaseLabel: "¥899 / 800 额度",
    dailyLimit: 1000,
    taskLimit: 1000,
    batchGroupLimit: 100,
    proxyLimit: null,
    deviceLimit: 1,
    deviceExpansionLimit: 5,
    capabilities: {
      ...coreCapabilities,
      xlsxExport: true,
      batchQueue: false,
      usageReports: true,
      auditLog: true,
    },
    plannedCapabilities: { batchQueue: true },
    features: [
      "包含专业版全部能力",
      "每天及单任务最多成功采集 1,000 条",
      "代理配置不限",
      "完整用量报表与操作审计",
      "可申请付费扩容至 5 台设备",
    ],
  },
];

export function getBizFinderPlan(id: BizFinderPlanId): BizFinderPlan {
  return BIZFINDER_PLANS.find((plan) => plan.id === id) ?? BIZFINDER_PLANS[0];
}

export function getPlanPurchaseLabel(plan: BizFinderPlan): string {
  return plan.purchaseLabel;
}
