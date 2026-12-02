const KEY = "app:settings";

export function loadSettings<T extends object>(defaults: T): T {
  try {
    const saved = localStorage.getItem(KEY);
    return saved ? { ...defaults, ...JSON.parse(saved) } : defaults;
  } catch {
    return defaults;
  }
}
