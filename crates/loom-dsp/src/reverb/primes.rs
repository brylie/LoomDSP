//! Prime line lengths, from a sieve made once (reverb.md, rule 7).

use super::LINES;

/// Which numbers up to a limit are prime, from a sieve of Eratosthenes made at
/// `new`. A length target can change on every frame under an assignment, and
/// a lookup here takes a few steps, where trial division takes hundreds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrimeTable {
    /// One bit per number, set when it is prime.
    bits: Box<[u64]>,
    /// The largest number the table knows.
    limit: usize,
}

impl PrimeTable {
    /// Sieves every number up to `limit` (at least 3).
    #[inline]
    #[must_use]
    pub fn new(limit: usize) -> Self {
        let limit = limit.max(3);
        let mut bits = vec![u64::MAX; limit / 64 + 1].into_boxed_slice();
        let mut clear = |n: usize| bits[n / 64] &= !(1 << (n % 64));
        clear(0);
        clear(1);
        let mut n = 2;
        while n * n <= limit {
            let mut multiple = n * n;
            while multiple <= limit {
                clear(multiple);
                multiple += n;
            }
            n += 1;
        }
        Self { bits, limit }
    }

    /// The largest number the table knows.
    #[inline]
    #[must_use]
    pub fn limit(&self) -> usize {
        self.limit
    }

    /// The bytes the table holds on the heap.
    #[inline]
    #[must_use]
    pub fn heap_bytes(&self) -> usize {
        core::mem::size_of_val(&*self.bits)
    }

    /// Whether `n` is prime. False above the limit.
    #[inline]
    #[must_use]
    pub fn is_prime(&self, n: usize) -> bool {
        n <= self.limit && self.bits[n / 64] & (1 << (n % 64)) != 0
    }

    /// The prime nearest `n`, the lower one on a tie, as
    /// [`crate::echo::nearest_prime`] gives. Above the limit, the largest
    /// prime the table knows.
    #[inline]
    #[must_use]
    pub fn nearest(&self, n: usize) -> usize {
        let n = n.clamp(2, self.limit);
        let mut distance = 0;
        loop {
            if distance < n && self.is_prime(n - distance) {
                return n - distance;
            }
            if self.is_prime(n + distance) {
                return n + distance;
            }
            distance += 1;
        }
    }

    /// The smallest prime above `n` for which `used` is false. When none is
    /// left up to the limit, the largest prime below `n` that is free. `n`
    /// itself is never a result, so it counts as used.
    ///
    /// The table must hold a free prime other than `n`. When it holds none, a
    /// debug build asserts, and a release build returns 2, which may be used,
    /// so the caller's lengths are no longer distinct.
    #[inline]
    #[must_use]
    pub fn next_free(&self, n: usize, used: impl Fn(usize) -> bool) -> usize {
        let free = |p: usize| self.is_prime(p) && !used(p);
        let found = (n + 1..=self.limit)
            .find(|&p| free(p))
            .or_else(|| (2..n.min(self.limit + 1)).rev().find(|&p| free(p)));
        debug_assert!(found.is_some(), "no free prime up to {}", self.limit);
        found.unwrap_or(2)
    }

    /// Eight distinct primes, each the nearest to its target in samples, that
    /// `taken` does not hold either. A result already used moves to the next
    /// free prime above it (rule 7). The table must hold at least eight
    /// primes more than `taken` does, or [`Self::next_free`] runs out.
    #[inline]
    #[must_use]
    pub fn distinct(&self, targets: &[f64; LINES], taken: &[usize]) -> [usize; LINES] {
        let mut primes = [0; LINES];
        for i in 0..LINES {
            let used = |p: usize| taken.contains(&p) || primes[..i].contains(&p);
            let mut prime = self.nearest(targets[i].round().max(0.0) as usize);
            if used(prime) {
                prime = self.next_free(prime, used);
            }
            primes[i] = prime;
        }
        primes
    }
}

#[cfg(test)]
mod tests;
