//! Speaking faster or slower without changing the tone, for the models that
//! have only one pace: the sound is cut in short pieces that overlap, each
//! taken from where it fits best with the one before (WSOLA).

pub fn pace(sound: &[f32], speed: f32, rate: u32) -> Vec<f32> {
    let half = rate as usize / 66;
    let reach = rate as usize / 100;
    if !(0.4..=3.0).contains(&speed) || (speed - 1.0).abs() < 0.01 || sound.len() < 4 * half + 2 * reach {
        return sound.to_vec();
    }
    let window: Vec<f32> = (0..2 * half).map(|i| 0.5 - 0.5 * (std::f32::consts::PI * i as f32 / half as f32).cos()).collect();
    let mut out = vec![0.0; (sound.len() as f32 / speed) as usize + 2 * half];
    let last = sound.len() - 2 * half;
    let (mut from, mut to) = (0, 0);
    out[..half].copy_from_slice(&sound[..half]);
    loop {
        for (i, w) in window.iter().enumerate().skip(if to == 0 { half } else { 0 }) {
            out[to + i] += sound[from + i] * w;
        }
        to += half;
        let wanted = (to as f32 * speed) as usize;
        // What would come next by itself, to be looked for around there.
        let next = from + half;
        if wanted > last || next > last || to + 2 * half > out.len() {
            break;
        }
        let alike = |at: usize| -> f32 { sound[next..next + half].iter().zip(&sound[at..at + half]).step_by(2).map(|(a, b)| a * b).sum() };
        from = (wanted.saturating_sub(reach)..=(wanted + reach).min(last)).step_by(2).map(|at| (at, alike(at))).fold((wanted, f32::MIN), |a, b| if b.1 > a.1 { b } else { a }).0;
    }
    out.truncate(to + half);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_tone() {
        let tone: Vec<f32> = (0..24_000).map(|i| (i as f32 * 200.0 * std::f32::consts::TAU / 24_000.0).sin()).collect();
        let crossings = |s: &[f32]| s.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count() as f32 / s.len() as f32 * 24_000.0;
        for speed in [0.7, 1.3, 1.8] {
            let out = pace(&tone, speed, 24_000);
            assert!((out.len() as f32 * speed / 24_000.0 - 1.0).abs() < 0.06, "{speed}: {}", out.len());
            assert!((crossings(&out) - 200.0).abs() < 8.0, "{speed}: {}", crossings(&out));
            assert!(out.iter().all(|s| s.abs() < 1.1));
        }
        assert_eq!(pace(&tone, 1.0, 24_000).len(), 24_000);
        assert_eq!(pace(&[0.0; 10], 1.5, 24_000).len(), 10);
    }
}
