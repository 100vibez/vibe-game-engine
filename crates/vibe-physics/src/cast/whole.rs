//! Whole numbers of any length, for the few comparisons that must not be rounded
//! ([`super::exact`]).

use std::cmp::Ordering;
use std::ops::{Add, Mul, Sub};

/// A whole number of any length.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Whole {
    is_negative: bool,
    /// The digits to the base of 2^32, the lowest first. The last one is not zero, and zero has
    /// none.
    digits: Vec<u32>,
}

impl Whole {
    fn new(is_negative: bool, mut digits: Vec<u32>) -> Self {
        while digits.last() == Some(&0) {
            digits.pop();
        }
        Self {
            is_negative: is_negative && !digits.is_empty(),
            digits,
        }
    }

    /// `number` times two to the power of `power`.
    pub(super) fn shifted(number: i32, power: u32) -> Self {
        let wide = u64::from(number.unsigned_abs()) << (power % 32);
        let mut digits = vec![0; (power / 32) as usize];
        digits.extend([wide as u32, (wide >> 32) as u32]);
        Self::new(number < 0, digits)
    }

    pub(super) fn is_zero(&self) -> bool {
        self.digits.is_empty()
    }

    pub(super) fn is_negative(&self) -> bool {
        self.is_negative
    }

    /// The order of the two numbers without their signs.
    fn order_of_size(&self, other: &Self) -> Ordering {
        let by_length = self.digits.len().cmp(&other.digits.len());
        by_length.then_with(|| self.digits.iter().rev().cmp(other.digits.iter().rev()))
    }

    /// The digits of the sum of the two numbers without their signs.
    fn sum_of_sizes(&self, other: &Self) -> Vec<u32> {
        let length = self.digits.len().max(other.digits.len());
        let digit = |number: &Self, at: usize| u64::from(*number.digits.get(at).unwrap_or(&0));
        let mut carried = 0;
        let sums = (0..=length).map(|at| {
            let sum = digit(self, at) + digit(other, at) + carried;
            carried = sum >> 32;
            sum as u32
        });
        sums.collect()
    }

    /// The digits of the difference without signs. `other` is no larger than this number.
    fn difference_of_sizes(&self, other: &Self) -> Vec<u32> {
        let mut borrowed = false;
        let less = self.digits.iter().enumerate().map(|(at, digit)| {
            let (less, first) = digit.overflowing_sub(*other.digits.get(at).unwrap_or(&0));
            let (less, second) = less.overflowing_sub(u32::from(borrowed));
            borrowed = first || second;
            less
        });
        less.collect()
    }

    /// The sum with `other`, whose sign is taken to be `is_negative`.
    fn with(&self, other: &Self, is_negative: bool) -> Self {
        if self.is_negative == is_negative {
            return Self::new(is_negative, self.sum_of_sizes(other));
        }
        if self.order_of_size(other) == Ordering::Less {
            return Self::new(is_negative, other.difference_of_sizes(self));
        }
        Self::new(self.is_negative, self.difference_of_sizes(other))
    }

    #[cfg(all(test, dim3))]
    pub(super) fn bits(&self) -> u32 {
        let last = self
            .digits
            .last()
            .map_or(0, |last| 32 - last.leading_zeros());
        last + 32 * (self.digits.len() as u32).saturating_sub(1)
    }
}

impl Add for &Whole {
    type Output = Whole;

    fn add(self, other: Self) -> Whole {
        self.with(other, other.is_negative)
    }
}

impl Sub for &Whole {
    type Output = Whole;

    fn sub(self, other: Self) -> Whole {
        self.with(other, !other.is_negative)
    }
}

impl Mul for &Whole {
    type Output = Whole;

    fn mul(self, other: Self) -> Whole {
        let mut digits = vec![0_u32; self.digits.len() + other.digits.len()];
        for (from, one) in self.digits.iter().enumerate() {
            let mut carried = 0;
            for (at, digit) in digits[from..].iter_mut().enumerate() {
                let two = other.digits.get(at).copied().unwrap_or(0);
                // No more than (2^32 - 1)^2 + 2 (2^32 - 1), which 64 bits hold.
                let sum = u64::from(*one) * u64::from(two) + u64::from(*digit) + carried;
                *digit = sum as u32;
                carried = sum >> 32;
            }
        }
        Whole::new(self.is_negative != other.is_negative, digits)
    }
}

impl Ord for Whole {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self.is_negative, other.is_negative) {
            (false, false) => self.order_of_size(other),
            (true, true) => other.order_of_size(self),
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
        }
    }
}

impl PartialOrd for Whole {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
