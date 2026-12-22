#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glitch {
    pub seed: u64,
    pub amount: f32,
    pub split: f32,
    pub opacity: f32,
    pub scan: bool,
    pub tint_a: [u8; 4],
    pub tint_b: [u8; 4],
    pub collapse: f32,
    pub erase: f32,
    pub erase_seed: u64,
}

impl Default for Glitch {
    fn default() -> Self {
        Self {
            seed: 1,
            amount: 0.0,
            split: 0.0,
            opacity: 1.0,
            scan: false,
            tint_a: [255, 0, 60, 255],
            tint_b: [0, 230, 255, 255],
            collapse: 0.0,
            erase: 0.0,
            erase_seed: 7,
        }
    }
}

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }

    pub fn step(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    pub fn unit(&mut self) -> f32 {
        (self.step() >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn range(&mut self, low: i32, high: i32) -> i32 {
        if high <= low {
            return low;
        }
        low + (self.step() % (high - low + 1) as u64) as i32
    }
}

pub fn tint(color: crate::Color) -> [u8; 4] {
    let a = color.a.clamp(0.0, 1.0);
    let channel = |value: f32| (value.clamp(0.0, 1.0) * a * 255.0).round() as u8;
    [
        channel(color.r),
        channel(color.g),
        channel(color.b),
        (a * 255.0).round() as u8,
    ]
}

fn scale(pixel: [u8; 4], factor: f32) -> [u8; 4] {
    if factor >= 1.0 {
        return pixel;
    }
    let f = factor.max(0.0);
    [
        (pixel[0] as f32 * f) as u8,
        (pixel[1] as f32 * f) as u8,
        (pixel[2] as f32 * f) as u8,
        (pixel[3] as f32 * f) as u8,
    ]
}

pub fn apply(src: &[u8], dst: &mut Vec<u8>, width: usize, height: usize, glitch: &Glitch) {
    let len = width * height * 4;
    dst.clear();
    dst.resize(len, 0);
    if src.len() < len || width == 0 || height == 0 || glitch.opacity <= 0.0 {
        return;
    }
    let mut rng = Rng::new(glitch.seed);
    let amount = glitch.amount.clamp(0.0, 1.0);
    let mut shift = vec![0i32; height];
    let mut kind = vec![0u8; height];
    let bands = (amount * 14.0).round() as usize;
    let reach = (width as f32 * 0.09 * amount) as i32;
    for _ in 0..bands {
        let y0 = rng.range(0, height as i32 - 1) as usize;
        let tall = rng.range(1, 3 + (amount * 34.0) as i32) as usize;
        let dx = rng.range(-reach, reach);
        let roll = rng.unit();
        let band = if roll < 0.12 * amount {
            1
        } else if roll < 0.22 * amount {
            2
        } else if roll < 0.3 * amount {
            3
        } else {
            0
        };
        for y in y0..(y0 + tall).min(height) {
            shift[y] = dx;
            kind[y] = band;
        }
    }
    let erase = glitch.erase.clamp(0.0, 1.0);
    if erase > 0.0 {
        let mut bands = Rng::new(glitch.erase_seed);
        let mut y = 0;
        while y < height {
            let tall = bands.range(2, 28) as usize;
            if bands.unit() < erase {
                for row in kind.iter_mut().skip(y).take(tall) {
                    *row = 1;
                }
            }
            y += tall;
        }
    }
    let collapse = glitch.collapse.clamp(0.0, 1.0);
    let keep = ((1.0 - collapse) * height as f32).max(1.0);
    let middle = height as f32 / 2.0;
    let split = glitch.split.round() as i32;
    let row = width * 4;
    let sample = |x: i32, y: usize| -> [u8; 4] {
        if x < 0 || x >= width as i32 {
            return [0; 4];
        }
        let at = y * row + x as usize * 4;
        [src[at], src[at + 1], src[at + 2], src[at + 3]]
    };
    for y in 0..height {
        let source_y = if collapse > 0.0 {
            let offset = (y as f32 - middle) / keep * height as f32;
            let sy = middle + offset;
            if sy < 0.0 || sy >= height as f32 || (y as f32 - middle).abs() > keep / 2.0 + 1.0 {
                continue;
            }
            sy as usize
        } else {
            y
        };
        let dx = shift[y];
        let band = kind[y];
        if band == 1 {
            continue;
        }
        let dark = glitch.scan && y % 3 == 0;
        let out = &mut dst[y * row..(y + 1) * row];
        for x in 0..width as i32 {
            let sx = x - dx;
            let mut pixel = if split != 0 {
                let r = sample(sx + split, source_y);
                let g = sample(sx, source_y);
                let b = sample(sx - split, source_y);
                let alpha = r[3].max(g[3]).max(b[3]);
                [r[0], g[1], b[2], alpha]
            } else {
                sample(sx, source_y)
            };
            if pixel[3] == 0 {
                continue;
            }
            if band == 2 {
                let tint = if (y / 2) % 2 == 0 {
                    glitch.tint_a
                } else {
                    glitch.tint_b
                };
                pixel = scale(tint, pixel[3] as f32 / 255.0);
            } else if band == 3 {
                pixel = [
                    pixel[3] - pixel[0],
                    pixel[3] - pixel[1],
                    pixel[3] - pixel[2],
                    pixel[3],
                ];
            }
            if dark {
                pixel = [
                    (pixel[0] as u16 * 3 / 5) as u8,
                    (pixel[1] as u16 * 3 / 5) as u8,
                    (pixel[2] as u16 * 3 / 5) as u8,
                    pixel[3],
                ];
            }
            pixel = scale(pixel, glitch.opacity);
            let at = x as usize * 4;
            out[at..at + 4].copy_from_slice(&pixel);
        }
    }
    let blocks = (amount * 10.0).round() as usize;
    for _ in 0..blocks {
        let x = rng.range(0, width as i32 - 1);
        let y = rng.range(0, height as i32 - 1);
        let at = y as usize * row + x as usize * 4;
        if src[at + 3] == 0 {
            continue;
        }
        let w = rng.range(2, 6 + (amount * 40.0) as i32);
        let h = rng.range(1, 2 + (amount * 6.0) as i32);
        let color = scale(
            if rng.unit() < 0.5 {
                glitch.tint_a
            } else {
                glitch.tint_b
            },
            glitch.opacity,
        );
        for by in y..(y + h).min(height as i32) {
            for bx in x..(x + w).min(width as i32) {
                let at = by as usize * row + bx as usize * 4;
                dst[at..at + 4].copy_from_slice(&color);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quiet_glitch_copies_the_source() {
        let src: Vec<u8> = (0..4 * 4 * 4).map(|i| (i % 251) as u8).collect();
        let mut src = src;
        for pixel in src.chunks_mut(4) {
            pixel[3] = 255;
        }
        let mut dst = Vec::new();
        apply(&src, &mut dst, 4, 4, &Glitch::default());
        assert_eq!(dst, src);
    }

    #[test]
    fn invisible_glitch_is_empty() {
        let src = vec![255u8; 8 * 8 * 4];
        let mut dst = Vec::new();
        apply(
            &src,
            &mut dst,
            8,
            8,
            &Glitch {
                opacity: 0.0,
                ..Glitch::default()
            },
        );
        assert!(dst.iter().all(|byte| *byte == 0));
    }

    #[test]
    fn strong_glitch_stays_in_bounds() {
        let src = vec![200u8; 64 * 32 * 4];
        let mut dst = Vec::new();
        for seed in 0..20 {
            apply(
                &src,
                &mut dst,
                64,
                32,
                &Glitch {
                    seed,
                    amount: 1.0,
                    split: 3.0,
                    scan: true,
                    collapse: 0.5,
                    ..Glitch::default()
                },
            );
            assert_eq!(dst.len(), 64 * 32 * 4);
        }
    }

    #[test]
    fn full_erase_clears_everything() {
        let src = vec![200u8; 16 * 64 * 4];
        let mut dst = Vec::new();
        apply(
            &src,
            &mut dst,
            16,
            64,
            &Glitch {
                erase: 1.0,
                ..Glitch::default()
            },
        );
        assert!(dst.iter().all(|byte| *byte == 0));
        apply(
            &src,
            &mut dst,
            16,
            64,
            &Glitch {
                erase: 0.5,
                ..Glitch::default()
            },
        );
        let kept = dst.chunks(16 * 4).filter(|row| row[3] != 0).count();
        assert!(kept > 0 && kept < 64, "{kept}");
    }

    #[test]
    fn rng_range_is_inclusive() {
        let mut rng = Rng::new(7);
        for _ in 0..200 {
            let value = rng.range(-2, 2);
            assert!((-2..=2).contains(&value));
        }
    }
}
