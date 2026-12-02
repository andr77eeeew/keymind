fn longest<'a>(words: &[&'a str]) -> Option<&'a str> {
    words
        .iter()
        .copied()
        .filter(|word| !word.starts_with('_'))
        .max_by_key(|word| word.len())
}
