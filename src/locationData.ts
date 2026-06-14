export type LocationCountry = {
  id: number;
  name: string;
  zhName: string;
  iso2: string;
  native: string;
  region: string;
  subregion: string;
  emoji: string;
};

export type LocationState = {
  id: number;
  name: string;
  zhName: string | null;
  country_code: string;
  iso2: string;
  type: string | null;
  native: string | null;
};

export type LocationCity = {
  id: number;
  name: string;
  zhName: string | null;
  state_code: string;
  country_code: string;
  native: string | null;
};

const locationAssetBase = `${import.meta.env?.BASE_URL ?? "/"}locations`;
const windowsReservedDeviceNames = new Set([
  "CON",
  "PRN",
  "AUX",
  "NUL",
  "COM1",
  "COM2",
  "COM3",
  "COM4",
  "COM5",
  "COM6",
  "COM7",
  "COM8",
  "COM9",
  "LPT1",
  "LPT2",
  "LPT3",
  "LPT4",
  "LPT5",
  "LPT6",
  "LPT7",
  "LPT8",
  "LPT9",
]);

export function getSafeLocationPathSegment(segment: string): string {
  const trimmedSegment = segment.trim();

  if (windowsReservedDeviceNames.has(trimmedSegment.toUpperCase())) {
    return `_${trimmedSegment}`;
  }

  return trimmedSegment;
}

export function getLocationAssetPath(
  countryCode: string,
  stateCode?: string,
): string {
  const safeCountryCode = encodeURIComponent(
    getSafeLocationPathSegment(countryCode),
  );

  if (!stateCode) {
    return `${safeCountryCode}/states.json`;
  }

  return `${safeCountryCode}/${encodeURIComponent(
    getSafeLocationPathSegment(stateCode),
  )}/cities.json`;
}

async function loadLocationJson<T>(path: string): Promise<T> {
  const response = await fetch(`${locationAssetBase}/${path}`);

  if (!response.ok) {
    throw new Error(`location data request failed: ${response.status}`);
  }

  return (await response.json()) as T;
}

export function getCountries(): Promise<LocationCountry[]> {
  return loadLocationJson<LocationCountry[]>("countries.json");
}

export async function getStatesOfCountry(
  countryCode: string,
): Promise<LocationState[]> {
  if (!countryCode) {
    return [];
  }

  return loadLocationJson<LocationState[]>(
    getLocationAssetPath(countryCode),
  );
}

export async function getCitiesOfState(
  countryCode: string,
  stateCode: string,
): Promise<LocationCity[]> {
  if (!countryCode || !stateCode) {
    return [];
  }

  return loadLocationJson<LocationCity[]>(
    getLocationAssetPath(countryCode, stateCode),
  );
}
