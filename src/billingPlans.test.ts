import assert from "node:assert/strict";
import test from "node:test";

import {
  BIZFINDER_PLANS,
  getBizFinderPlan,
  getPlanPurchaseLabel,
  type BizFinderPlanId,
} from "./billingPlans.js";

test("defines the approved four-tier BizFinder package catalog", () => {
  assert.deepEqual(
    BIZFINDER_PLANS.map((plan) => [
      plan.id,
      plan.credits,
      plan.priceCents,
      plan.dailyLimit,
      plan.taskLimit,
    ]),
    [
      ["free", 20, 0, 10, 20],
      ["advanced", 200, 29900, 200, 200],
      ["professional", 400, 49900, 500, 500],
      ["business", 800, 89900, 1000, 1000],
    ],
  );
  assert.deepEqual(
    BIZFINDER_PLANS.slice(1).map((plan) => plan.sku),
    ["PLUS_200_299", "PRO_400_499", "ULTRA_800_899"],
  );
});

test("separates reliable core features from paid efficiency features", () => {
  const free = getBizFinderPlan("free");
  const plus = getBizFinderPlan("advanced");
  const pro = getBizFinderPlan("professional");
  const ultra = getBizFinderPlan("business");

  for (const plan of [free, plus, pro, ultra]) {
    assert.equal(plan.capabilities.completeBusinessFields, true);
    assert.equal(plan.capabilities.pauseResume, true);
    assert.equal(plan.capabilities.csvTaskExport, true);
  }
  assert.equal(free.capabilities.xlsxExport, false);
  assert.equal(plus.capabilities.xlsxExport, true);
  assert.equal(plus.proxyLimit, 1);
  assert.equal(pro.proxyLimit, 5);
  assert.equal(ultra.proxyLimit, null);
  assert.equal(pro.batchGroupLimit, 20);
  assert.equal(ultra.batchGroupLimit, 100);
  assert.equal(pro.capabilities.batchQueue, false);
  assert.equal(ultra.capabilities.batchQueue, false);
  assert.equal(pro.plannedCapabilities.batchQueue, true);
  assert.equal(ultra.plannedCapabilities.batchQueue, true);
  assert.equal(pro.deviceExpansionLimit, 3);
  assert.equal(ultra.deviceExpansionLimit, 5);
});

test("formats fixed package purchases without deriving integer per-credit prices", () => {
  const ids: BizFinderPlanId[] = ["free", "advanced", "professional", "business"];
  assert.deepEqual(
    ids.map((id) => getPlanPurchaseLabel(getBizFinderPlan(id))),
    ["注册赠送 20 额度", "¥299 / 200 额度", "¥499 / 400 额度", "¥899 / 800 额度"],
  );
});
