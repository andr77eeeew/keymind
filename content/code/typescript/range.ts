export function* range(start: number, end: number, step = 1) {
  if (step === 0) {
    throw new RangeError("step must not be 0");
  }
  for (let i = start; step > 0 ? i < end : i > end; i += step) {
    yield i;
  }
}

console.log([...range(10, 0, -3)]); // [10, 7, 4, 1]
