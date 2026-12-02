type Result<T> = { ok: true; value: T } | { ok: false; error: string };

export function parseAge(input: string): Result<number> {
  const age = Number(input.trim());
  if (!Number.isInteger(age) || age < 0 || age > 150) {
    return { ok: false, error: `"${input}" is not an age` };
  }
  return { ok: true, value: age };
}
