import assert from "node:assert/strict";
import test from "node:test";
import {
  buildStreetViewScriptReport,
  parseStreetViewArgs,
} from "./street-view-check.mjs";

test("street view script report includes google and mapillary URLs with key", () => {
  const report = buildStreetViewScriptReport({
    env: { VITE_GOOGLE_MAPS_API_KEY: "test key" },
    lat: 41.390205,
    lng: 2.154007,
    name: "Alpha Shop",
  });

  assert.equal(report.status, "google_embed_configured");
  assert.equal(report.target.name, "Alpha Shop");
  assert.equal(
    report.googleEmbedUrl,
    "https://www.google.com/maps/embed/v1/streetview?key=test+key&location=41.390205%2C2.154007&fov=80&pitch=0",
  );
  assert.equal(
    report.mapillaryUrl,
    "https://www.mapillary.com/app/?lat=41.390205&lng=2.154007&z=17",
  );
});

test("street view script report treats missing google key as non-fatal", () => {
  const report = buildStreetViewScriptReport({
    env: {},
    lat: 41.390205,
    lng: 2.154007,
    name: "Alpha Shop",
  });

  assert.equal(report.status, "missing_google_key");
  assert.equal(report.googleEmbedUrl, null);
  assert.match(report.message, /VITE_GOOGLE_MAPS/);
});

test("street view script rejects invalid coordinates", () => {
  assert.throws(
    () =>
      buildStreetViewScriptReport({
        env: {},
        lat: 120,
        lng: 2.154007,
        name: "Bad Shop",
      }),
    /lat must be between -90 and 90/,
  );
});

test("street view script parses CLI arguments", () => {
  assert.deepEqual(
    parseStreetViewArgs([
      "--lat",
      "41.390205",
      "--lng",
      "2.154007",
      "--name",
      "Alpha Shop",
    ]),
    {
      lat: 41.390205,
      lng: 2.154007,
      name: "Alpha Shop",
      json: false,
    },
  );
});
