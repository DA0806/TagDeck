use std::f64::consts::SQRT_2;

/// A single Second-Order Section (biquad) in Direct Form II Transposed:
/// `y[n] = b0 * x[n] + z0`
/// `z0' = b1 * x[n] - a1 * y[n] + z1`
/// `z1' = b2 * x[n] - a2 * y[n]`
#[derive(Debug, Clone, Copy)]
pub struct SosCoefficients {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButterworthKind {
    Lowpass,
    Highpass,
}

/// Designs an order-2 Butterworth Second-Order Section using the bilinear transform,
/// matching `scipy.signal.butter(2, cutoff / nyquist, btype=..., output="sos")`.
pub fn design_butterworth_order2(
    kind: ButterworthKind,
    cutoff_hz: f64,
    sample_rate_hz: f64,
) -> SosCoefficients {
    if sample_rate_hz <= 0.0 || !sample_rate_hz.is_finite() || !cutoff_hz.is_finite() {
        return SosCoefficients {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        };
    }

    let nyquist = 0.5 * sample_rate_hz;
    if cutoff_hz <= 0.0 {
        return match kind {
            ButterworthKind::Lowpass => SosCoefficients {
                b0: 0.0,
                b1: 0.0,
                b2: 0.0,
                a1: 0.0,
                a2: 0.0,
            },
            ButterworthKind::Highpass => SosCoefficients {
                b0: 1.0,
                b1: 0.0,
                b2: 0.0,
                a1: 0.0,
                a2: 0.0,
            },
        };
    }

    if cutoff_hz >= nyquist * 0.999 {
        return match kind {
            ButterworthKind::Lowpass => SosCoefficients {
                b0: 1.0,
                b1: 0.0,
                b2: 0.0,
                a1: 0.0,
                a2: 0.0,
            },
            ButterworthKind::Highpass => SosCoefficients {
                b0: 0.0,
                b1: 0.0,
                b2: 0.0,
                a1: 0.0,
                a2: 0.0,
            },
        };
    }

    // Pre-warped digital frequency tangent: K = tan(pi * fc / fs)
    let k = (std::f64::consts::PI * cutoff_hz / sample_rate_hz).tan();
    let k2 = k * k;
    let norm = 1.0 + SQRT_2 * k + k2;
    let a1 = 2.0 * (k2 - 1.0) / norm;
    let a2 = (1.0 - SQRT_2 * k + k2) / norm;

    match kind {
        ButterworthKind::Lowpass => {
            let b0 = k2 / norm;
            SosCoefficients {
                b0,
                b1: 2.0 * b0,
                b2: b0,
                a1,
                a2,
            }
        }
        ButterworthKind::Highpass => {
            let b0 = 1.0 / norm;
            SosCoefficients {
                b0,
                b1: -2.0 * b0,
                b2: b0,
                a1,
                a2,
            }
        }
    }
}

/// Computes the step-response steady-state initial filter delay `[z0, z1]`
/// for a Direct-Form II Transposed second-order section, matching `scipy.signal.sosfilt_zi`.
pub fn compute_sos_zi(c: SosCoefficients) -> [f64; 2] {
    let denom = 1.0 + c.a1 + c.a2;
    if denom.abs() < 1e-15 {
        return [0.0, 0.0];
    }
    let y_ss = (c.b0 + c.b1 + c.b2) / denom;
    let z0 = y_ss - c.b0;
    let z1 = c.b2 - c.a2 * y_ss;
    [z0, z1]
}

/// Stateful Direct-Form II Transposed biquad filter section.
#[derive(Debug, Clone)]
pub struct SosSection {
    coeffs: SosCoefficients,
    z0: f64,
    z1: f64,
}

impl SosSection {
    pub fn new(coeffs: SosCoefficients, initial_zi: [f64; 2]) -> Self {
        Self {
            coeffs,
            z0: initial_zi[0],
            z1: initial_zi[1],
        }
    }

    pub fn from_butterworth(kind: ButterworthKind, cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let coeffs = design_butterworth_order2(kind, cutoff_hz, sample_rate_hz);
        let zi = compute_sos_zi(coeffs);
        Self::new(coeffs, zi)
    }

    #[inline]
    pub fn coeffs(&self) -> SosCoefficients {
        self.coeffs
    }

    #[inline]
    pub fn state(&self) -> [f64; 2] {
        [self.z0, self.z1]
    }

    #[inline]
    pub fn process_sample(&mut self, x: f64) -> f64 {
        let y = self.coeffs.b0 * x + self.z0;
        self.z0 = self.coeffs.b1 * x - self.coeffs.a1 * y + self.z1;
        self.z1 = self.coeffs.b2 * x - self.coeffs.a2 * y;
        y
    }
}

/// A cascade of SOS sections that carries state seamlessly across chunks.
#[derive(Debug, Clone)]
pub struct SosCascade {
    sections: Vec<SosSection>,
}

impl SosCascade {
    pub fn new(sections: Vec<SosSection>) -> Self {
        Self { sections }
    }

    /// Computes initial `zi` for the cascade given a unit step input (equivalent to `sosfilt_zi`
    /// on cascaded single-section profiles).
    #[inline]
    pub fn process_sample(&mut self, mut x: f64) -> f64 {
        for s in &mut self.sections {
            x = s.process_sample(x);
        }
        x
    }

    pub fn sections(&self) -> &[SosSection] {
        &self.sections
    }
}
