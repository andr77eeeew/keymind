export function debounce<T extends unknown[]>(
  action: (...args: T) => void,
  delay = 200,
): (...args: T) => void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  return (...args) => {
    clearTimeout(timer);
    timer = setTimeout(() => action(...args), delay);
  };
}
