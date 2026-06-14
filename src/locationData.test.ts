import assert from "node:assert/strict";
import test from "node:test";
import { getLocationAssetPath } from "./locationData.js";

test("location asset paths avoid Windows reserved device names", () => {
  assert.equal(getLocationAssetPath("GB", "CON"), "GB/_CON/cities.json");
});

test("location asset paths keep ordinary country and state codes stable", () => {
  assert.equal(getLocationAssetPath("CN"), "CN/states.json");
  assert.equal(getLocationAssetPath("CN", "GD"), "CN/GD/cities.json");
});
