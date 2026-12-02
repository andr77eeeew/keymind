func wordFreq(r io.Reader) map[string]int {
	freq := map[string]int{}
	scanner := bufio.NewScanner(r)
	scanner.Split(bufio.ScanWords)
	for scanner.Scan() {
		word := strings.Trim(scanner.Text(), ".,!?;:()\"")
		freq[strings.ToLower(word)]++
	}
	return freq
}
