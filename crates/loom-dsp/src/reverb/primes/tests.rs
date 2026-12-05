use super::*;
use crate::echo::nearest_prime;

/// The sieve agrees with trial division, and the nearest prime is the one
/// `echo::nearest_prime` gives.
#[test]
fn the_sieve_agrees_with_trial_division() {
    let table = PrimeTable::new(5000);
    let trial = |n: usize| n >= 2 && (2..n).take_while(|d| d * d <= n).all(|d| !n.is_multiple_of(d));
    for n in 0..=5000 {
        assert_eq!(table.is_prime(n), trial(n), "{n}");
    }
    for n in 0..4900 {
        assert_eq!(table.nearest(n), nearest_prime(n), "{n}");
    }
    assert!(!table.is_prime(5003), "past the limit");
    assert_eq!(table.limit(), 5000);
    assert!(table.heap_bytes() >= 5000 / 8);
}

/// Above the limit, the nearest is the largest prime the table knows.
#[test]
fn past_the_limit_is_the_largest_known_prime() {
    let table = PrimeTable::new(100);
    assert_eq!(table.nearest(1000), 97);
    assert_eq!(table.next_free(97, |_| false), 89);
}

/// A table with fewer free primes than the lines need asserts in a debug
/// build, where a release build would give a prime twice.
#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "no free prime")]
fn too_small_a_table_asserts() {
    let _ = PrimeTable::new(3).distinct(&[3.0; LINES], &[]);
}

/// Equal targets move to the next prime up, and taken primes are skipped.
#[test]
fn distinct_primes_skip_what_is_used() {
    let table = PrimeTable::new(1000);
    let primes = table.distinct(&[100.0; LINES], &[]);
    assert_eq!(primes, [101, 103, 107, 109, 113, 127, 131, 137]);
    let others = table.distinct(&[100.0, 104.0, 108.0, 112.0, 126.0, 130.0, 136.0, 138.0], &primes);
    for p in others {
        assert!(table.is_prime(p) && !primes.contains(&p), "{p} in {others:?}");
    }
    let mut sorted = others;
    sorted.sort_unstable();
    assert!(sorted.windows(2).all(|pair| pair[0] != pair[1]), "{others:?}");
}
