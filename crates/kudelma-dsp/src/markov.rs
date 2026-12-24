//! A first-order Markov chain over a few states, learned by counting moves.
//!
//! A first-order chain picks each next state from chances that depend only
//! on the current state (A. A. Markov, 1906). The chances are learned from
//! a played line: each move from state `a` to state `b` adds one count, and
//! the chance of `b` after `a` is that count over all counts out of `a`.
//! That ratio is the maximum-likelihood estimate of the move's chance
//! (T. W. Anderson and L. A. Goodman, "Statistical Inference about Markov
//! Chains", Annals of Mathematical Statistics 28, 1957, pages 89 to 110).
//! C. Ames, "The Markov Process as a Compositional Model: A Survey and
//! Tutorial", Leonardo 22, 1989, pages 175 to 187, shows the use for
//! melody: a line keeps the moves it was taught, in their proportions, but
//! never quite repeats.
//!
//! The table is a fixed array of counts, so learning and picking allocate
//! nothing. A pick takes a number `u` from 0 up to 1 and walks the row's
//! running total until it passes `u` times the row's total (inverse
//! transform sampling), so an even `u` gives each move its share.
//!
//! ```
//! use kudelma_dsp::markov::Chain;
//!
//! let mut chain = Chain::default();
//! chain.add(0, 1);
//! chain.add(0, 1);
//! chain.add(0, 2);
//! // Two thirds of the row goes to state 1, one third to state 2.
//! assert_eq!(chain.pick(0, 0.5), Some(1));
//! assert_eq!(chain.pick(0, 0.9), Some(2));
//! assert_eq!(chain.pick(1, 0.5), None);
//! ```

/// The most states a chain has.
pub const MAX_STATES: usize = 32;

/// The counts of moves between up to [`MAX_STATES`] states.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chain {
    /// `counts[a][b]` is how many times state `b` followed state `a`.
    counts: [[u16; MAX_STATES]; MAX_STATES],
}

impl Default for Chain {
    #[inline]
    fn default() -> Self {
        Self {
            counts: [[0; MAX_STATES]; MAX_STATES],
        }
    }
}

impl Chain {
    /// A chain with no moves.
    pub const EMPTY: Chain = Chain {
        counts: [[0; MAX_STATES]; MAX_STATES],
    };

    /// Counts one move from `from` to `to`. A count stops at 65 535 rather
    /// than wrap. A state past [`MAX_STATES`] is ignored.
    #[inline]
    pub fn add(&mut self, from: usize, to: usize) {
        if let Some(count) = self.counts.get_mut(from).and_then(|row| row.get_mut(to)) {
            *count = count.saturating_add(1);
        }
    }

    /// How many times `to` followed `from`; 0 for a state past the table.
    #[inline]
    pub fn count(&self, from: usize, to: usize) -> u16 {
        self.counts.get(from).and_then(|row| row.get(to)).copied().unwrap_or(0)
    }

    /// All the counts out of `from`.
    #[inline]
    pub fn row_total(&self, from: usize) -> u32 {
        self.counts
            .get(from)
            .map_or(0, |row| row.iter().map(|&c| u32::from(c)).sum())
    }

    /// All the counts in the table: how many moves it has learned.
    #[inline]
    pub fn moves(&self) -> u32 {
        (0..MAX_STATES).map(|from| self.row_total(from)).sum()
    }

    /// The next state after `from`, for `u` from 0 up to 1, each move taking
    /// its share of `u` in state order. `None` when `from` has no moves out.
    /// A `u` outside 0 to 1, or NaN, is held to the nearest end.
    #[inline]
    pub fn pick(&self, from: usize, u: f32) -> Option<usize> {
        let total = self.row_total(from);
        if total == 0 {
            return None;
        }
        let u = if u.is_nan() { 0.0 } else { u.clamp(0.0, 1.0) };
        // The point in the row's running total; the last move takes u = 1.
        let target = ((f64::from(u) * f64::from(total)) as u32).min(total - 1);
        let mut running = 0;
        for (to, &count) in self.counts[from].iter().enumerate() {
            running += u32::from(count);
            if target < running {
                return Some(to);
            }
        }
        None
    }

    /// The weight of each move out of `from` when the learned counts are
    /// added to a prior row, written into `out`, and their total. The prior
    /// is scaled to sum to `weight`, so it counts as `weight` moves already
    /// learned: the chance of `b` is `(weight × prior[b] / Σ prior +
    /// count(from, b))` over `(weight + row_total(from))`, the posterior
    /// mean of a Dirichlet prior (A. Gelman and others, *Bayesian Data
    /// Analysis*, 3rd edition, 2013, section 5.3). Only the states the prior
    /// row covers get a weight; the rest of `out` is set to 0. A prior that
    /// is negative or not finite counts as 0.
    #[inline]
    pub fn blended_weights(&self, from: usize, prior: &[f64], weight: f64, out: &mut [f64]) -> f64 {
        let states = prior.len().min(MAX_STATES);
        let prior = &prior[..states];
        let sum: f64 = prior.iter().filter(|p| p.is_finite() && **p > 0.0).sum();
        let scale = if sum > 0.0 && weight > 0.0 { weight / sum } else { 0.0 };
        let row = self.counts.get(from);
        let mut total = 0.0;
        for (to, w) in out.iter_mut().enumerate() {
            *w = if to < states {
                let p = prior[to];
                let p = if p.is_finite() && p > 0.0 { p * scale } else { 0.0 };
                p + row.map_or(0.0, |row| f64::from(row[to]))
            } else {
                0.0
            };
            total += *w;
        }
        total
    }

    /// The next state after `from` when the learned counts are added to a
    /// prior row, for `u` from 0 up to 1, by the weights of
    /// [`Chain::blended_weights`]. Only the states the prior row covers can
    /// be picked. `None` when every weight is 0. A `u` outside 0 to 1, or
    /// NaN, is held to the nearest end.
    #[inline]
    pub fn pick_blended(&self, from: usize, prior: &[f64], weight: f64, u: f32) -> Option<usize> {
        let mut weights = [0.0; MAX_STATES];
        let total = self.blended_weights(from, prior, weight, &mut weights);
        if total <= 0.0 {
            return None;
        }
        let u = if u.is_nan() { 0.0 } else { u.clamp(0.0, 1.0) };
        let target = f64::from(u) * total;
        let mut running = 0.0;
        let mut last = None;
        for (to, &w) in weights.iter().enumerate() {
            if w <= 0.0 {
                continue;
            }
            running += w;
            last = Some(to);
            if target < running {
                return last;
            }
        }
        last
    }

    /// Forgets every move.
    #[inline]
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests;
