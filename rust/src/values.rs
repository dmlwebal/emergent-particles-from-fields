//! Measured values, the same as in ../values.js. Sources are in ../VARIABLES-AND-SOURCES.md.
pub const FERMI: f64 = 1.1663787e-5; // per GeV^2
pub const ALPHA_INV: f64 = 137.035999177;
pub const HIGGS: f64 = 125.13; // GeV
pub const TOP: f64 = 172.60; // GeV
pub const K_B: f64 = 8.617333262e-14; // GeV per kelvin

/// Resting strength of the Higgs field in GeV, about 246.22. This is 1 in simulator units.
pub fn vev() -> f64 { 1.0 / (std::f64::consts::SQRT_2 * FERMI).sqrt() }
/// Newton's constant in simulator units.
pub fn newton() -> f64 { 6.70883e-39 * vev() * vev() }
