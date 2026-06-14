import {
  access,
  mkdir,
  readdir,
  readFile,
  writeFile,
} from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { getSafeLocationPathSegment } from "./location-paths.mjs";

const rootDir = path.resolve(fileURLToPath(new URL("..", import.meta.url)));
const packageDataDir = path.join(
  rootDir,
  "node_modules",
  "@countrystatecity",
  "countries",
  "dist",
  "data",
);
const outputDir = path.join(rootDir, "public", "locations");
const forceGenerate = process.argv.includes("--force");
const zhRegionNames = new Intl.DisplayNames(["zh-CN"], { type: "region" });

function assertInsideRoot(targetPath) {
  const relativePath = path.relative(rootDir, targetPath);

  if (relativePath.startsWith("..") || path.isAbsolute(relativePath)) {
    throw new Error(`Refusing to write outside project root: ${targetPath}`);
  }
}

async function readJson(filePath) {
  return JSON.parse(await readFile(filePath, "utf8"));
}

function getZhCountryName(country, meta) {
  return (
    meta?.translations?.["zh-CN"] ||
    zhRegionNames.of(country.iso2) ||
    country.native ||
    country.name
  );
}

function getZhName(item) {
  return item.translations?.["zh-CN"] || item.native || null;
}

function compactCountry(country, meta) {
  return {
    id: country.id,
    name: country.name,
    zhName: getZhCountryName(country, meta),
    iso2: country.iso2,
    native: country.native,
    region: country.region,
    subregion: country.subregion,
    emoji: country.emoji,
  };
}

function compactState(state) {
  return {
    id: state.id,
    name: state.name,
    zhName: getZhName(state),
    country_code: state.country_code,
    iso2: state.iso2,
    type: state.type,
    native: state.native,
  };
}

function compactCity(city) {
  return {
    id: city.id,
    name: city.name,
    zhName: getZhName(city),
    state_code: city.state_code,
    country_code: city.country_code,
    native: city.native,
  };
}

function getCodeFromDataDirName(dirName) {
  return dirName.slice(dirName.lastIndexOf("-") + 1);
}

async function writeJson(filePath, data) {
  assertInsideRoot(filePath);
  await mkdir(path.dirname(filePath), { recursive: true });
  await writeFile(filePath, `${JSON.stringify(data)}\n`);
}

async function main() {
  assertInsideRoot(outputDir);

  const requiredOutputFiles = [
    path.join(outputDir, "countries.json"),
    path.join(outputDir, "CN", "states.json"),
    path.join(outputDir, "CN", "GD", "cities.json"),
  ];
  const hasExistingOutput = await Promise.all(
    requiredOutputFiles.map((filePath) =>
      access(filePath)
        .then(() => true)
        .catch(() => false),
    ),
  );

  if (!forceGenerate && hasExistingOutput.every(Boolean)) {
    console.log(
      `Location data already exists in ${path.relative(rootDir, outputDir)}. Use --force to regenerate.`,
    );
    return;
  }

  const countries = await readJson(path.join(packageDataDir, "countries.json"));
  const countryDirs = await readdir(packageDataDir, { withFileTypes: true });
  const countryDirByCode = new Map(
    countryDirs
      .filter((entry) => entry.isDirectory())
      .map((entry) => [getCodeFromDataDirName(entry.name), entry.name]),
  );

  let stateCount = 0;
  let cityCount = 0;
  const compactCountries = [];

  for (const country of countries) {
    const countryDirName = countryDirByCode.get(country.iso2);

    if (!countryDirName) {
      compactCountries.push(compactCountry(country, null));
      continue;
    }

    const countryInputDir = path.join(packageDataDir, countryDirName);
    const countryOutputDir = path.join(
      outputDir,
      getSafeLocationPathSegment(country.iso2),
    );
    const countryMeta = await readJson(path.join(countryInputDir, "meta.json"));
    const states = await readJson(path.join(countryInputDir, "states.json"));
    const stateDirs = await readdir(countryInputDir, { withFileTypes: true });
    const stateDirByCode = new Map(
      stateDirs
        .filter((entry) => entry.isDirectory())
      .map((entry) => [getCodeFromDataDirName(entry.name), entry.name]),
    );

    compactCountries.push(compactCountry(country, countryMeta));
    stateCount += states.length;
    await writeJson(
      path.join(countryOutputDir, "states.json"),
      states.map(compactState),
    );

    for (const state of states) {
      const stateDirName = stateDirByCode.get(state.iso2);
      const cities = stateDirName
        ? await readJson(path.join(countryInputDir, stateDirName, "cities.json"))
        : [];

      cityCount += cities.length;
      await writeJson(
        path.join(
          countryOutputDir,
          getSafeLocationPathSegment(state.iso2),
          "cities.json",
        ),
        cities.map(compactCity),
      );
    }
  }

  await writeJson(path.join(outputDir, "countries.json"), compactCountries);

  console.log(
    `Generated ${countries.length} countries, ${stateCount} states, ${cityCount} cities in ${path.relative(
      rootDir,
      outputDir,
    )}`,
  );
}

main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
