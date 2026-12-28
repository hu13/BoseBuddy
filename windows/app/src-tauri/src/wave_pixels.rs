use super::{battery_color, draw_digits, ICON_SIZE};

const REST: [u8; 7] = [1, 2, 3, 5, 3, 2, 1];

#[derive(Default)]
pub struct Bars([u8; 7]);

impl Bars {
    pub fn active(&self) -> bool {
        self.0 != [0; 7]
    }

    // A quiet meter keeps the resting wave. No meter restores the full digits.
    pub fn frame(&mut self, peak: Option<f32>) -> Option<[u8; 7]> {
        match peak {
            Some(peak) => Some(self.sample(peak)),
            None => {
                *self = Self::default();
                None
            }
        }
    }

    pub fn delay_ms(&self, idle_secs: u64) -> u64 {
        if self.active() {
            100
        } else if idle_secs < 10 {
            250
        } else {
            1000
        }
    }

    fn sample(&mut self, peak: f32) -> [u8; 7] {
        self.0.rotate_left(1);
        self.0[6] = if peak > 0.001 {
            1 + (peak.sqrt() * 4.0).ceil().min(4.0) as u8
        } else {
            0
        };
        if self.active() {
            self.0.map(|h| h.max(1))
        } else {
            REST
        }
    }
}

/// Keep the digits fixed in the top ten logical pixels. Each bar occupies
/// one column at 16px, with a clear row between the two regions.
pub fn pixels(level: u8, light: bool, heights: [u8; 7]) -> Vec<u8> {
    let color = battery_color(level, light);
    let mut rgba = draw_digits(level, color, true);
    for (i, height) in heights.into_iter().enumerate() {
        let x = 2 + 4 * i;
        for y in ICON_SIZE - 2 * usize::from(height.min(5))..ICON_SIZE {
            let start = (y * ICON_SIZE + x) * 4;
            rgba[start..start + 4].copy_from_slice(&color);
            rgba[start + 4..start + 8].copy_from_slice(&color);
        }
    }
    rgba
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_settles_and_peak_history_scrolls() {
        let mut bars = Bars::default();
        assert_eq!(bars.sample(0.0), REST);
        assert_eq!(bars.sample(1.0)[6], 5);
        assert_eq!(bars.sample(0.0)[5], 5);
        for _ in 0..5 {
            bars.sample(0.0);
        }
        assert_eq!(bars.sample(0.0), REST);
        assert!(!bars.active());
    }

    #[test]
    fn losing_the_meter_restores_classic_and_resets_history() {
        let mut bars = Bars::default();
        assert_eq!(bars.frame(None), None);
        assert_eq!(bars.frame(Some(0.0)), Some(REST));
        assert_eq!(bars.delay_ms(10), 1000);
        bars.frame(Some(0.5));
        assert_eq!(bars.delay_ms(10), 100);
        assert_eq!(bars.frame(None), None);
        assert_eq!(bars.frame(Some(0.0)), Some(REST));
        assert_eq!(bars.delay_ms(0), 250);
    }

    #[test]
    fn all_levels_keep_digits_clear_and_stable() {
        for level in 0..=100 {
            for light in [false, true] {
                let a = pixels(level, light, REST);
                let b = pixels(level, light, [5; 7]);
                let split = 22 * ICON_SIZE * 4;
                assert_eq!(a[..split], b[..split]);
                assert_ne!(a[split..], b[split..]);
                assert!(a[20 * ICON_SIZE * 4..split].iter().all(|&v| v == 0));
                assert!(a[..split]
                    .chunks_exact(4)
                    .any(|p| p == battery_color(level, light)));
            }
        }
    }
}
