//! A linear model of the reward that knows how sure it is, and Thompson sampling on it. See ADR-0031.
//!
//! The reward of a choice is a weighted sum of a few numbers that describe it. What is learned is a
//! mean for each weight and how the weights vary together. To choose, one set of weights is drawn
//! from that, and the choice that is best for this draw wins. Where the model is unsure the draws
//! differ, so it tries things out, and it stops by itself once it knows.

use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};

/// Scatter of a reward with a full weight, before there are any to measure it on: 7%.
const NOISE: f64 = 0.07;
/// How many rewards that first guess is worth.
const NOISE_WEIGHT: f64 = 10.0;

type Vector<const N: usize> = [f64; N];
type Matrix<const N: usize> = [[f64; N]; N];

#[derive(Debug, Clone, PartialEq)]
pub struct Linear<const N: usize> {
    pub mean: Vector<N>,
    /// Triangular, with `spread * spread^T` the covariance of the weights.
    spread: Matrix<N>,
    /// Scatter of a reward with a full weight.
    pub noise: f64,
}

/// One reward: what described the choice, what came of it, and how much it counts, from 0 to 1.
#[derive(Debug, Clone, Copy)]
pub struct Row<const N: usize> {
    pub features: Vector<N>,
    pub reward: f64,
    pub weight: f64,
}

impl<const N: usize> Linear<N> {
    /// Learns from `rows`, starting from weights around `mean` that vary by `deviation`.
    pub fn fit(mean: &Vector<N>, deviation: &Vector<N>, rows: &[Row<N>]) -> Self {
        // Two rounds: the scatter is measured around the first fit, and weighs the second.
        let first = Self::with_noise(mean, deviation, rows, NOISE);
        let (mut squares, mut count) = (NOISE_WEIGHT * NOISE * NOISE, NOISE_WEIGHT);
        for row in rows {
            squares += row.weight * (row.reward - dot(&first.mean, &row.features)).powi(2);
            count += 1.0;
        }
        Self::with_noise(mean, deviation, rows, (squares / count).sqrt())
    }

    fn with_noise(mean: &Vector<N>, deviation: &Vector<N>, rows: &[Row<N>], noise: f64) -> Self {
        // The precision and the pull of the start, with one term added for each reward.
        let mut precision = [[0.0; N]; N];
        let mut pull = [0.0; N];
        for i in 0..N {
            precision[i][i] = 1.0 / (deviation[i] * deviation[i]);
            pull[i] = mean[i] * precision[i][i];
        }
        for row in rows {
            let weight = row.weight / (noise * noise);
            for i in 0..N {
                pull[i] += weight * row.features[i] * row.reward;
                for (sum, other) in precision[i].iter_mut().zip(row.features) {
                    *sum += weight * row.features[i] * other;
                }
            }
        }
        let root = cholesky(&precision);
        let inverse = invert_lower(&root);
        // precision = L L^T, so its inverse is L^-T L^-1, and L^-T is the spread.
        let mut spread = [[0.0; N]; N];
        for i in 0..N {
            for j in 0..N {
                spread[i][j] = inverse[j][i];
            }
        }
        let mut half = [0.0; N];
        for i in 0..N {
            half[i] = dot(&inverse[i], &pull);
        }
        let mut found = [0.0; N];
        for i in 0..N {
            found[i] = dot(&spread[i], &half);
        }
        Self {
            mean: found,
            spread,
            noise,
        }
    }

    /// One plausible set of weights. The same seed gives the same one.
    pub fn draw(&self, seed: u64) -> Vector<N> {
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let mut normal = [0.0; N];
        for value in &mut normal {
            *value = standard_normal(&mut rng);
        }
        let mut weights = self.mean;
        for (weight, row) in weights.iter_mut().zip(&self.spread) {
            *weight += dot(row, &normal);
        }
        weights
    }
}

pub fn dot<const N: usize>(a: &Vector<N>, b: &Vector<N>) -> f64 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

/// Between 0 and 1, never either of them.
pub fn open_unit(rng: &mut ChaCha8Rng) -> f64 {
    (f64::from(rng.next_u32()) + 0.5) / (f64::from(u32::MAX) + 1.0)
}

/// The Box-Muller transform.
pub fn standard_normal(rng: &mut ChaCha8Rng) -> f64 {
    let (radius, turn) = (open_unit(rng), open_unit(rng));
    (-2.0 * radius.ln()).sqrt() * (std::f64::consts::TAU * turn).cos()
}

/// The lower triangle `L` with `L L^T` equal to a positive definite matrix.
fn cholesky<const N: usize>(matrix: &Matrix<N>) -> Matrix<N> {
    let mut lower = [[0.0; N]; N];
    for i in 0..N {
        for j in 0..=i {
            let known: f64 = (0..j).map(|k| lower[i][k] * lower[j][k]).sum();
            lower[i][j] = if i == j {
                (matrix[i][i] - known).max(f64::MIN_POSITIVE).sqrt()
            } else {
                (matrix[i][j] - known) / lower[j][j]
            };
        }
    }
    lower
}

#[allow(clippy::needless_range_loop)] // The indexes are those of the formula.
fn invert_lower<const N: usize>(lower: &Matrix<N>) -> Matrix<N> {
    let mut inverse = [[0.0; N]; N];
    for column in 0..N {
        for i in column..N {
            let known: f64 = (column..i).map(|k| lower[i][k] * inverse[k][column]).sum();
            let one = if i == column { 1.0 } else { 0.0 };
            inverse[i][column] = (one - known) / lower[i][i];
        }
    }
    inverse
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(count: usize, truth: [f64; 3], noise: f64) -> Vec<Row<3>> {
        let mut rng = ChaCha8Rng::seed_from_u64(9);
        (0..count)
            .map(|_| {
                let features = [1.0, standard_normal(&mut rng), standard_normal(&mut rng)];
                let reward = dot(&truth, &features) + noise * standard_normal(&mut rng);
                Row {
                    features,
                    reward,
                    weight: 1.0,
                }
            })
            .collect()
    }

    const START: [f64; 3] = [0.0, 0.01, 0.0];
    const LOOSE: [f64; 3] = [0.05; 3];

    #[test]
    fn with_no_rewards_it_keeps_the_start() {
        let model = Linear::fit(&START, &LOOSE, &[]);
        for (found, start) in model.mean.iter().zip(START) {
            assert!((found - start).abs() < 1e-12);
        }
        assert!((model.noise - NOISE).abs() < 1e-12);
    }

    #[test]
    fn many_rewards_show_the_truth_and_the_scatter() {
        let truth = [0.02, -0.03, 0.04];
        let model = Linear::fit(&START, &LOOSE, &rows(3000, truth, 0.05));
        for (found, truth) in model.mean.iter().zip(truth) {
            assert!((found - truth).abs() < 0.005, "{found} for {truth}");
        }
        assert!((model.noise - 0.05).abs() < 0.003, "{}", model.noise);
    }

    #[test]
    fn draws_scatter_as_the_model_is_unsure() {
        let deviation = |model: &Linear<3>, index: usize| {
            let draws: Vec<f64> = (0..2000).map(|seed| model.draw(seed)[index]).collect();
            let mean = draws.iter().sum::<f64>() / 2000.0;
            (draws.iter().map(|d| (d - mean).powi(2)).sum::<f64>() / 2000.0).sqrt()
        };
        let unsure = Linear::fit(&START, &LOOSE, &[]);
        assert!((deviation(&unsure, 1) - 0.05).abs() < 0.003);
        let sure = Linear::fit(&START, &LOOSE, &rows(400, [0.0; 3], 0.07));
        // The error of a weight from 400 rewards is about 0.07 / 20.
        assert!((deviation(&sure, 1) - 0.0035).abs() < 0.0007);
        assert_eq!(sure.draw(5), sure.draw(5));
    }

    #[test]
    fn a_light_reward_moves_it_less() {
        let row = |weight| Row {
            features: [1.0, 0.0, 0.0],
            reward: 0.1,
            weight,
        };
        let of = |weight| Linear::fit(&START, &LOOSE, &[row(weight)]).mean[0];
        assert!(of(0.1) > 0.0 && of(0.1) < of(1.0) / 3.0);
    }
}
