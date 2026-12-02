fn count_lines(path: &Path) -> Result<usize, io::Error> {
    let file = BufReader::new(File::open(path)?);
    let mut count = 0;
    for line in file.lines() {
        if !line?.trim().is_empty() {
            count += 1;
        }
    }
    Ok(count)
}
