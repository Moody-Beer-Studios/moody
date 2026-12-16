//! Empirical response curves fitted by register. All coefficients are built
//! at initialisation. No recordings are used for synthesis or loaded at runtime.
use super::scale::curve;

pub(super) struct Voicing {
    midi: u8,
    f: f64,
    intrinsic: f64,
    leakage: f64,
    level: f64,
    pub body_drive: f64,
}

pub(super) struct Response {
    pub loss: f64,
    pub radiation: f64,
    pub pickup: f64,
    pub compliance: f64,
}

impl Voicing {
    pub fn new(midi: u8, f: f64) -> Self {
        let lin = |data: &[(u8, f64)]| curve(midi, data);
        let leakage = lin(&[
            (21, 0.12),
            (33, 0.20),
            (39, 0.36),
            (48, 0.46),
            (54, 0.57),
            (60, 1.33),
            (68, 1.57),
            (73, 1.65),
            (84, 1.47),
            (96, 1.26),
            (108, 2.3),
        ]);
        let intrinsic = lin(&[(21, 0.13), (36, 0.19), (48, 0.22), (60, 0.14), (69, 0.12), (84, 0.25), (96, 0.38), (108, 0.85)]);
        let level = lin(&[
            (21, 0.56),
            (32, 0.76),
            (41, 0.98),
            (48, 0.86),
            (60, 0.86),
            (72, 1.18),
            (78, 1.03),
            (86, 0.82),
            (96, 0.72),
            (108, 0.62),
        ]);

        Self {
            midi,
            f,
            intrinsic,
            leakage,
            level,
            body_drive: lin(&[(21, 0.0015), (48, 0.003), (60, 0.0065), (72, 0.0105), (84, 0.020), (96, 0.016), (108, 0.013)]),
        }
    }

    pub fn partial(&self, n: usize, freq: f64) -> Response {
        let Self { midi, f, level, intrinsic, leakage, .. } = *self;
        let lin = |data: &[(u8, f64)]| curve(midi, data);
        let khz = freq * 0.001;
        let loss = intrinsic + 0.075 * khz + 0.038 * khz.powi(2) + 0.05 * ((n as f64).sqrt() - 1.);
        let mobility = 1. + 0.16 * (freq * 0.036).sin();
        let radiation = (leakage + 0.21 * khz + 0.018 * khz.powi(2)) * mobility;
        // Keep spectral balance independent of the overall speed of radiation.
        let nominal = (0.27 + 0.43 * khz + 0.085 * khz.powi(2)) * mobility;
        let treble = (f / 440.).powf(0.82).clamp(1., 5.8);
        let low_mode = 1. + 0.7 / (n as f64).powi(2) / (1. + (f / 300.).powi(4));
        let highpass = (1. + (79. / freq).powi(6)).sqrt().recip();
        let rolloff = 1.
            / (1.
                + (freq / lin(&[(21, 3760.), (42, 3650.), (55, 2760.), (69, 2460.), (80, 2200.), (96, 2450.), (108, 4200.)]))
                    .powi(8))
            .sqrt();
        let bass = 1. / (1. + (freq / 565.).powi(4)).sqrt();
        let rolloff = rolloff * (1. + lin(&[(21, 0.78), (32, 0.72), (40, 0.), (108, 0.)]) * (bass - 1.));
        let color = if n == 1 {
            lin(&[(21, 1.), (48, 1.), (54, 0.89), (60, 2.12), (68, 1.40), (75, 1.), (108, 1.)])
        } else if n == 2 {
            lin(&[(21, 1.), (54, 1.), (60, 0.64), (65, 0.96), (68, 0.88), (72, 0.36), (80, 0.42), (96, 0.6), (108, 1.)])
        } else {
            lin(&[
                (21, 0.9),
                (38, 1.),
                (48, 1.18),
                (56, 1.74),
                (60, 0.94),
                (64, 1.56),
                (67, 1.44),
                (72, 0.6),
                (80, 0.50),
                (108, 1.),
            ])
        };
        let body = 1.
            + lin(&[(21, 0.), (43, 0.), (53, 0.82), (61, 1.48), (67, 1.05), (72, 0.), (108, 0.)])
                * (-((freq - 1430.) / 620.).powi(2)).exp();
        let compliance = (((freq - f).max(0.) / 930.).min(1.)).sqrt()
            * lin(&[(21, 0.22), (35, 0.4), (46, 0.87), (60, 1.), (72, 1.0), (86, 0.52), (108, 0.12)]);
        let presence = 1.
            + 0.7
                * (-((freq - 2250.) / 550.).powi(2)).exp()
                * lin(&[(21, 0.), (36, 0.54), (60, 1.), (70, 0.53), (76, 0.), (108, 0.)]);
        // Keep the low-order upper-register partials present as the note decays.
        let treble_support = if n == 1 { 1. } else { lin(&[(21, 1.), (66, 1.), (72, 1.37), (82, 1.94), (94, 2.), (108, 1.)]) };
        let pickup = treble_support
            * presence
            * (0.72 * compliance).exp()
            * body
            * treble
            * low_mode
            * level
            * color
            * highpass
            * rolloff
            * (nominal / radiation).sqrt();
        Response { loss, radiation, pickup, compliance }
    }
}
