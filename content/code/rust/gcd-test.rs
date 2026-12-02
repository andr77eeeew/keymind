const fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { gcd(b, a % b) }
}

#[cfg(test)]
mod tests {
    use super::gcd;

    #[test]
    fn it_finds_the_greatest_common_divisor() {
        assert_eq!(gcd(48, 36), 12);
        assert_eq!(gcd(7, 0), 7, "zero divides by anything");
    }
}
