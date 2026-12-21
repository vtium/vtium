//! An optional console postcard. The only input is baked RGB light from Ray.
//! The two output formats share a grid of upper and lower half blocks.
//!
//! References:
//! - ADR-1010 D3: CP437 playback wraps at the last column.
#![forbid(unsafe_code)]
use std::f32::consts::TAU;
use std::io::{self, IsTerminal, Write};
use std::time::{Duration, Instant};

type Pixel = [u8; 3];
const FRAMES: usize = 49;
const RAY: &[u8; 84 * 70 * 3 * FRAMES] = include_bytes!("pendant.rgb");
const LETTERS: [[u8; 7]; 5] = [
    [
        0b1100011, 0b1100011, 0b1100011, 0b1100011, 0b0110110, 0b0111110, 0b0011100,
    ],
    [127, 127, 28, 28, 28, 28, 28],
    [62, 62, 28, 28, 28, 62, 62],
    [99, 99, 99, 99, 99, 127, 62],
    [99, 119, 127, 127, 107, 99, 99],
];

fn logo(x: f32, y: f32) -> bool {
    if !(0.0..39.).contains(&x) || !(0.0..7.).contains(&y) {
        return false;
    }
    let col = x as usize;
    col % 8 < 7 && LETTERS[col / 8][y as usize] & (64 >> (col % 8)) != 0
}
fn pixel(x: f32, y: f32, n: usize) -> [f32; 3] {
    let t = n as f32 / FRAMES as f32;
    let phase = TAU * t;
    let dx = x - 19.5;
    let dy = y - 24.5;
    let r = dx.abs() + dy.abs();
    let glow = (-r / 11.).exp();
    let mut c = [3. + 7. * glow, 6. + 60. * glow, 19. + 70. * glow];
    let hash = (x.floor() as u32 * 3199 + y.floor() as u32 * 8713).wrapping_mul(0x9e3779b9);
    let hash = hash ^ (hash >> 16);
    if hash.is_multiple_of(131) && (x.fract() - 0.5).abs() < 0.45 && (y.fract() - 0.5).abs() < 0.45
    {
        let star = 0.6 + 0.35 * (phase + hash.rem_euclid(57) as f32).sin();
        c = [78. * star, 186. * star, 214. * star];
    }
    if (y - 24.5).abs() > 20. && (y - 24.5).abs() < 21. && (3.0..77.).contains(&x) {
        let l = if !(8.0..=72.).contains(&x) { 1. } else { 0.22 };
        c = [22. * l, 208. * l, 207. * l];
    }
    if r < 18.5 && r > 17.4 {
        c = if dx * dy > 0. {
            [29., 89., 126.]
        } else {
            [65., 181., 179.]
        };
    }
    // A sapphire surround. Trace the moving pendant inside four beveled faces.
    if r < 15.5 {
        let u = ((dx * 1.67 + 42.).clamp(0., 83.)) as usize;
        let v = ((dy * 1.67 + 36.).clamp(0., 69.)) as usize;
        let i = ((n * 70 + v) * 84 + u) * 3;
        let [a, b, d] = [RAY[i] as f32, RAY[i + 1] as f32, RAY[i + 2] as f32];
        let l = (0.24 * a + 0.57 * b + 0.19 * d - 32.).max(0.);
        let f = match (dx > 0., dy > 0.) {
            (false, false) => 1.,
            (false, true) => 0.32,
            (true, false) => 0.6,
            _ => 0.8,
        };
        let f = if r > 12.5 { 1.3 - f } else { f };
        c = [
            l * 1.45 + (a - b) * 1.55 + 5.,
            l * 2.1 + 64. * f + (b - a),
            l * 2.35 + 75. * f + (d - b) * 1.5,
        ];
        if r > 14.5 || r > 11.6 && r < 12.3 {
            c = [54. + 142. * f, 145. + 110. * f, 173. + 82. * f];
        }
    }
    // Light enters from the left and splits beyond the pavilion.
    let spectrum = [
        [255., 90., 97.],
        [255., 156., 68.],
        [255., 228., 112.],
        [73., 255., 163.],
        [67., 202., 255.],
        [156., 119., 255.],
    ];
    if dx < -14. && (dy + 0.26 * (dx + 14.)).abs() < 0.59 {
        c = [185., 247., 255.];
    }
    if dx > 11. && x < 77. {
        let spread = (dx - 11.) * 0.079 + 0.62;
        let band = ((dy - 1. - 0.11 * (dx - 11.) - 0.42 * phase.sin()) / spread + 2.).floor();
        if (0.0..6.).contains(&band) {
            let gain = if x < 37. {
                0.98
            } else {
                0.12 + 0.18 * (0.5 + 0.5 * (x * 0.19 - phase).cos())
            };
            c = spectrum[band as usize].map(|z| z * gain);
        }
    }
    let py = (y - 17.0) / 2.;
    let px = x - 37.5 + (py - 3.5) * 0.24;
    if logo(px, py) {
        let l = py / 7.;
        let edge = !logo(px - 0.45, py - 0.45);
        let shine = (1. - ((px + py - 60. * t + 8.) / 3.).abs()).max(0.);
        let bevel = if edge { 0.34 } else { 0. };
        let facet = if py < 3.4 + 0.44 * ((px / 5.).floor() % 3.) {
            0.16
        } else {
            0.
        };
        let g = shine + bevel + facet;
        c = [
            165. * (1. - l).powi(3) + 230. * g,
            226. - 75. * l + 124. * g,
            245. - 53. * l + 80. * g,
        ];
    } else if logo(px - 0.8, py - 0.84) {
        c = [9., 57., 94.];
    }
    if (y - 36.5).abs() < 0.5 && (42.0..72.).contains(&x) {
        c = spectrum[((x - 42.) / 5.) as usize];
    }
    // Four-point highlights on the girdle.
    for (i, (sx, sy)) in [(12., 17.), (28., 31.), (37., 17.)].iter().enumerate() {
        let u = (x - sx).abs();
        let v = (y - sy).abs();
        let power = (1. - (u.min(v) * 1.6 + u.max(v) * 0.24)).max(0.)
            * (0.68 + 0.32 * (phase + i as f32 * 2.).cos());
        for z in &mut c {
            *z += power * 245.;
        }
    }
    c
}

fn draw(w: usize, n: usize) -> Vec<Pixel> {
    let s = w as f32 / 80.;
    (0..w * w * 5 / 8)
        .map(|i| {
            let mut color = [0.; 3];
            for a in [0.25, 0.75] {
                for b in [0.25, 0.75] {
                    let p = pixel(
                        ((i % w) as f32 + a) / s,
                        ((i / w) as f32 + b) / s,
                        n % FRAMES,
                    );
                    for j in 0..3 {
                        color[j] += 0.25 * p[j];
                    }
                }
            }
            color.map(|v| v.round() as u8)
        })
        .collect()
}

fn encode(w: usize, pixels: &[Pixel], live: bool) -> Vec<u8> {
    let mut out = Vec::new();
    let mut previous = [None; 2];
    for (y, pair) in pixels.chunks_exact(2 * w).enumerate() {
        if live {
            write!(out, "\x1b[{};1H", y + 1).unwrap();
        }
        for x in 0..w {
            for k in 0..2 {
                let rgb = pair[x + k * w];
                if previous[k] != Some(rgb) {
                    let [r, g, b] = rgb;
                    write!(out, "\x1b[{};2;{r};{g};{b}m", 38 + 10 * k).unwrap();
                    previous[k] = Some(rgb);
                }
            }
            if live {
                out.extend_from_slice("▀".as_bytes());
            } else {
                out.push(223);
            }
        }
    }
    out.extend_from_slice(b"\x1b[0m");
    out
}

fn still(w: usize, pixels: &[Pixel]) -> Vec<u8> {
    let mut out = encode(w, pixels, false);
    let mut record = [0u8; 128];
    record[..7].copy_from_slice(b"SAUCE00");
    record[7..82].fill(b' ');
    record[7..18].copy_from_slice(b"VTium Prism");
    record[82..90].copy_from_slice(b"20261220");
    record[90..94].copy_from_slice(&(out.len() as u32).to_le_bytes());
    record[94..96].copy_from_slice(&[1, 1]);
    record[96..98].copy_from_slice(&(w as u16).to_le_bytes());
    record[98..100].copy_from_slice(&((w * 5 / 16) as u16).to_le_bytes());
    record[105] = 2;
    record[106..113].copy_from_slice(b"IBM VGA");
    out.push(26);
    out.extend_from_slice(&record);
    out
}
#[expect(
    clippy::disallowed_methods,
    reason = "This standalone player paces terminal writes. Frame generation uses only the frame number."
)]
fn play(out: &mut impl Write, w: usize) -> io::Result<()> {
    let start = Instant::now();
    for n in 0..FRAMES {
        out.write_all(&encode(w, &draw(w, n), true))?;
        out.flush()?;
        std::thread::sleep(
            (start + Duration::from_millis(80 * (n + 1) as u64))
                .saturating_duration_since(Instant::now()),
        );
    }
    writeln!(out, "\x1b[{};1H", w * 5 / 16)
}

fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let (mode, w) = match args.as_slice() {
        [mode, size] if size == "80" || size == "160" => {
            (mode.as_str(), if size == "80" { 80 } else { 160 })
        }
        _ => return Err(io::Error::other("Use prism still|play|rgb 80|160.")),
    };
    let mut out = io::stdout().lock();
    match mode {
        "still" if !out.is_terminal() => out.write_all(&still(w, &draw(w, 4))),
        "rgb" if !out.is_terminal() => {
            for n in 0..FRAMES {
                out.write_all(draw(w, n).as_flattened())?;
            }
            Ok(())
        }
        "play"
            if out.is_terminal()
                && std::env::var_os("NO_COLOR").is_none()
                && std::env::var("TERM").is_ok_and(|s| s != "dumb" && !s.is_empty()) =>
        {
            play(&mut out, w)
        }
        _ => Err(io::Error::other(
            "Redirect still or rgb to a file. Play needs a color terminal.",
        )),
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_grids_are_complete_and_have_a_sauce_record() {
        for w in [80usize, 160] {
            let frame = draw(w, 0);
            assert_eq!(frame.len(), w * w * 5 / 8);
            let bytes = still(w, &frame);
            let end = bytes.len() - 128;
            assert_eq!(&bytes[end..end + 7], b"SAUCE00");
            assert_eq!(bytes[end + 96], w as u8);
            assert_eq!(bytes[end + 98], (w * 5 / 16) as u8);
            assert_eq!(
                bytes[..end].iter().filter(|&&b| b == 223).count(),
                w * w * 5 / 16
            );
        }
    }

    #[test]
    fn motion_returns_to_its_first_frame() {
        assert_ne!(draw(80, 0), draw(80, 13));
        assert_eq!(draw(80, 0), draw(80, 49));
    }
}
