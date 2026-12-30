//! A small random number generator for the property tests, so that they need no
//! dependency and every failure can be repeated from its seed.

// Not every test that includes this file needs all of it.
#![allow(dead_code)]

use elamx_core::failure::default_additional_values;
use elamx_core::model::Material;

pub struct Random(u64);

impl Random {
    pub fn new(seed: u64) -> Self {
        Random(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x1234_5678_9abc_def1)
    }

    /// xorshift64*.
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    pub fn within(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn index(&mut self, count: usize) -> usize {
        (self.next() % count as u64) as usize
    }

    pub fn chance(&mut self, one_in: usize) -> bool {
        self.index(one_in) == 0
    }

    /// The values that break formulas.
    pub fn extreme(&mut self) -> f64 {
        const VALUES: [f64; 16] = [
            0.0, -0.0, 1.0, -1.0, 1e-300, -1e-300, 1e-12, 1e12, 1e160, -1e160, 1e300, -1e300, f64::MAX, f64::INFINITY,
            f64::NEG_INFINITY, f64::NAN,
        ];
        VALUES[self.index(VALUES.len())]
    }

    /// An ordinary unidirectional ply.
    pub fn material(&mut self, id: &str) -> Material {
        let e_nor = self.within(5.0e3, 2.0e4);
        let mut m = Material::new(id, id, self.within(3.0e4, 3.0e5), e_nor, self.within(0.2, 0.4), self.within(3.0e3, 8.0e3), 1.6e-9);
        m.r_par_ten = self.within(800.0, 3000.0);
        m.r_par_com = self.within(500.0, 1700.0);
        m.r_nor_ten = self.within(20.0, 90.0);
        m.r_nor_com = self.within(100.0, 300.0);
        m.r_shear = self.within(40.0, 130.0);
        m.alpha_t_par = self.within(-1.0e-6, 8.0e-6);
        m.alpha_t_nor = self.within(1.0e-5, 4.0e-5);
        m.beta_nor = self.within(0.0, 0.005);
        m.additional_values = default_additional_values();
        m
    }
}
