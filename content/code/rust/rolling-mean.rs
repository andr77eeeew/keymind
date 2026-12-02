/// Mean of the last `window` samples.
pub fn rolling_mean(samples: &[f64], window: usize) -> Vec<f64> {
    let mut out = Vec::with_capacity(samples.len());
    for i in 0..samples.len() {
        let start = (i + 1).saturating_sub(window);
        let slice = &samples[start..=i];
        out.push(slice.iter().sum::<f64>() / slice.len() as f64);
    }
    out
}
