type Params = Record<string, string | number | undefined>;

export function queryString(params: Params): string {
  const parts = Object.entries(params)
    .filter(([, value]) => value !== undefined)
    .map(([key, value]) => `${key}=${encodeURIComponent(value!)}`);
  return parts.length > 0 ? `?${parts.join("&")}` : "";
}
