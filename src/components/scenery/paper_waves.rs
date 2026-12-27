use super::{Frame, Scene};

const TONES: [f32; 7] = [146.0, 114.0, 86.0, 61.0, 41.0, 25.0, 11.0];
const EDGES: [f32; 6] = [0.13, 0.27, 0.43, 0.60, 0.76, 0.90];
const ACROSS: [f32; 2] = [0.87, -0.5];
const DOWNWARD: [f32; 2] = [0.5, 0.87];
const FOLD_LENGTH: f32 = 34.0;
const FOLD_REACH: f32 = 24.0;
const SHADOW_LENGTH: f32 = 15.0;
const SHADOW_REACH: f32 = 60.0;
const SHADOW_STRENGTH: f32 = 0.5;

#[derive(Default)]
pub struct PaperWaves;

#[derive(Clone, Copy)]
struct EdgePoint {
    position: f32,
    sharpness: f32,
}

fn edge_height(layer: usize, along: f32, seconds: f32) -> f32 {
    let layer = layer as f32;
    let sway = seconds * (0.16 + 0.025 * layer);
    let direction = if (layer as usize).is_multiple_of(2) {
        1.0
    } else {
        -1.0
    };
    17.0 * (along / 27.0 + layer * 2.1 + sway * direction).sin()
        + 15.0 * (along / 49.0 + layer * 4.7 - sway * 0.8).sin()
        + 13.0 * (along / 93.0 + layer * 1.3 + sway * 0.6).sin()
}

impl Scene for PaperWaves {
    fn draw(&mut self, frame: &Frame, pixels: &mut [u8]) {
        let unit = 1.0 / frame.scale as f32;
        let seconds = frame.seconds as f32;
        let (width, height) = (frame.width as f32 * unit, frame.height as f32 * unit);
        let depth = DOWNWARD[0] * width + DOWNWARD[1] * height;
        let leftmost = ACROSS[1] * height - FOLD_REACH - 2.0;
        let span = (ACROSS[0] * width - leftmost + FOLD_REACH + 4.0) as usize;

        let edges: Vec<[EdgePoint; EDGES.len()]> = (0..=span)
            .map(|step| {
                let along = leftmost + step as f32;
                std::array::from_fn(|layer| {
                    let here = edge_height(layer, along, seconds);
                    let slope = edge_height(layer, along + 1.0, seconds) - here;
                    EdgePoint {
                        position: EDGES[layer] * depth + here,
                        sharpness: 1.0 / (1.0 + slope * slope).sqrt(),
                    }
                })
            })
            .collect();
        let folds: Vec<f32> = (0..=depth as usize + 1)
            .map(|down| FOLD_REACH * (down as f32 / FOLD_LENGTH + seconds * 0.11).sin())
            .collect();
        let shadows: Vec<f32> = (0..=SHADOW_REACH as usize)
            .map(|away| 1.0 - SHADOW_STRENGTH * (-(away as f32) / SHADOW_LENGTH).exp())
            .collect();

        for (row, line) in pixels.chunks_exact_mut(frame.width).enumerate() {
            let y = row as f32 * unit;
            let mut layer = 0;
            for (column, pixel) in line.iter_mut().enumerate() {
                let x = column as f32 * unit;
                let down = x * DOWNWARD[0] + y * DOWNWARD[1];
                let along = x * ACROSS[0] + y * ACROSS[1] + folds[down as usize];
                let edges = &edges[(along - leftmost) as usize];
                let past = |edge: usize| (down - edges[edge].position) * edges[edge].sharpness;
                while layer < EDGES.len() && past(layer) > -0.5 * unit {
                    layer += 1;
                }
                while layer > 0 && past(layer - 1) <= -0.5 * unit {
                    layer -= 1;
                }
                let tone_of = |layer: usize| {
                    let away = layer.checked_sub(1).map_or(SHADOW_REACH, past);
                    let shade = shadows.get(away.max(0.0) as usize);
                    TONES[layer] * shade.copied().unwrap_or(1.0)
                };
                let mut tone = tone_of(layer);
                if layer > 0 {
                    let covered = past(layer - 1) / unit + 0.5;
                    if covered < 1.0 {
                        let above = tone_of(layer - 1);
                        tone = above + (tone - above) * covered;
                    }
                }
                *pixel = tone as u8;
            }
        }
    }
}
