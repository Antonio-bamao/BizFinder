#!/usr/bin/env node

import { fileURLToPath } from "node:url";

const DEFAULT_NAME = "Selected business";

export function parseStreetViewArgs(args) {
  const parsed = {
    lat: null,
    lng: null,
    name: DEFAULT_NAME,
    json: false,
  };

  for (let index = 0; index < args.length; index += 1) {
    const arg = args[index];

    if (arg === "--json") {
      parsed.json = true;
      continue;
    }

    if (arg === "--lat" || arg === "--lng" || arg === "--name") {
      const value = args[index + 1];
      if (!value) {
        throw new Error(`${arg} requires a value`);
      }
      index += 1;

      if (arg === "--lat") {
        parsed.lat = Number(value);
      } else if (arg === "--lng") {
        parsed.lng = Number(value);
      } else {
        parsed.name = value;
      }
      continue;
    }

    throw new Error(`unsupported argument: ${arg}`);
  }

  if (parsed.lat === null) {
    throw new Error("--lat is required");
  }

  if (parsed.lng === null) {
    throw new Error("--lng is required");
  }

  return parsed;
}

export function buildStreetViewScriptReport({ env, lat, lng, name }) {
  validateCoordinate("lat", lat, -90, 90);
  validateCoordinate("lng", lng, -180, 180);

  const apiKey = getStreetViewApiKey(env);
  const mapillaryUrl = buildMapillaryFallbackUrl({ lat, lng });

  if (!apiKey) {
    return {
      status: "missing_google_key",
      message:
        "Set VITE_GOOGLE_MAPS_EMBED_API_KEY or VITE_GOOGLE_MAPS_API_KEY to enable Google Street View Embed.",
      target: { name, lat, lng },
      googleEmbedUrl: null,
      mapillaryUrl,
    };
  }

  return {
    status: "google_embed_configured",
    message:
      "Google Street View Embed URL is configured. Runtime UI will still probe getPanorama before embedding.",
    target: { name, lat, lng },
    googleEmbedUrl: buildGoogleStreetViewEmbedUrl({ apiKey, lat, lng }),
    mapillaryUrl,
  };
}

function getStreetViewApiKey(env) {
  const key =
    env.VITE_GOOGLE_MAPS_EMBED_API_KEY?.trim() ||
    env.VITE_GOOGLE_MAPS_API_KEY?.trim();

  return key || null;
}

function buildGoogleStreetViewEmbedUrl({ apiKey, lat, lng }) {
  const params = new URLSearchParams({
    key: apiKey,
    location: `${lat},${lng}`,
    fov: "80",
    pitch: "0",
  });

  return `https://www.google.com/maps/embed/v1/streetview?${params.toString()}`;
}

function buildMapillaryFallbackUrl({ lat, lng }) {
  const params = new URLSearchParams({
    lat: String(lat),
    lng: String(lng),
    z: "17",
  });

  return `https://www.mapillary.com/app/?${params.toString()}`;
}

function validateCoordinate(name, value, min, max) {
  if (!Number.isFinite(value)) {
    throw new Error(`${name} must be a finite number`);
  }

  if (value < min || value > max) {
    throw new Error(`${name} must be between ${min} and ${max}`);
  }
}

function formatReport(report) {
  const lines = [
    `Street view check: ${report.target.name}`,
    `Coordinates: ${report.target.lat}, ${report.target.lng}`,
    `Status: ${report.status}`,
    `Message: ${report.message}`,
    `Google Embed: ${report.googleEmbedUrl ?? "not configured"}`,
    `Mapillary: ${report.mapillaryUrl}`,
  ];

  return lines.join("\n");
}

function main() {
  try {
    const args = parseStreetViewArgs(process.argv.slice(2));
    const report = buildStreetViewScriptReport({
      env: process.env,
      lat: args.lat,
      lng: args.lng,
      name: args.name,
    });

    if (args.json) {
      console.log(JSON.stringify(report, null, 2));
    } else {
      console.log(formatReport(report));
    }
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    console.error(`street-view-check failed: ${message}`);
    process.exitCode = 1;
  }
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  main();
}
