struct Fibonacci(u64, u64);

impl Iterator for Fibonacci {
    type Item = u64;

    fn next(&mut self) -> Option<Self::Item> {
        let value = self.0;
        let sum = self.0.checked_add(self.1)?;
        (self.0, self.1) = (self.1, sum);
        Some(value)
    }
}
