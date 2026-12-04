//! A vtlook's spatial filters as the chain of shader pieces that
//! vtium-render's pipeline draws a frame through, built at one display's
//! size. The console builds a display's chain here when it sets up the
//! display's pipeline, and vtium-config builds the Effects tab's picture
//! through the same chain, so the picture shows what the console draws.
//!
//! References:
//! - ADR-1305 D2: a shader's `#pragma vtium time` and `#pragma vtium feedback` lines declare what it reads, and only a shader that declares the time gets its names.
//! - ADR-1304 D3: the reach is worked out for each display, when vtium sets that display's pipeline up, and the caps of 25 reads a pass and 256 pixels of reach.
//! - ADR-1304 D6: a chain past a cap at the size of one of the head's displays is an error of the checking stage.
//! - ADR-1304 D11, its note of 2026-11-30: the Effects tab previews a vtlook's spatial filters through the console's GPU pipeline.

use std::sync::Arc;

use vtium_render::filter::{Declaration, Fixed, Kind, Layer};
use vtium_render::gpu::{Chain, Param, Piece, Spatial};
use vtium_settings::vtlook;

use crate::words;

/// The chain of spatial filters that `look` draws with on a display whose
/// upright frame is `width` by `height` pixels: each filter's shader, with
/// the values the vtlook sets, its reach worked out at that size, and
/// whether its header declares that it reads the time or its previous
/// frame.
/// `Spatial::None` for a vtlook with no spatial filter. A filter vtium
/// declares with no shader file, such as `crt`, has no piece, so the frame
/// leaves it out.
///
/// A reach the shader's expression cannot give at that size, a piece
/// vtium-render refuses, and a chain whose reach or reads pass a cap are
/// errors of the vtlook's checking stage, which `Err` reports as the
/// vtlook reader reports its errors.
pub fn chain(look: &vtlook::Vtlook, width: u32, height: u32) -> Result<Spatial, vtlook::Failure> {
    let of = look.spatial.len();
    let fails =
        |line: Option<usize>, part: Option<vtlook::Part>, message: String| vtlook::Failure {
            reports: vec![vtlook::Report {
                vtlook: look.name.clone(),
                file: look.file.clone(),
                line,
                part,
                stage: vtlook::Stage::Checking,
                message,
            }],
            more: 0,
        };
    let mut pieces = Vec::with_capacity(of);
    for (i, filter) in look.spatial.iter().enumerate() {
        let Some(shader) = &filter.shader else {
            continue;
        };
        let part = Some(vtlook::Part::Filter {
            layer: Layer::Spatial,
            name: filter.declaration.name.to_owned(),
            place: i.saturating_add(1),
            of,
        });
        let values: Vec<(&str, vtlook::Value)> = filter
            .values
            .iter()
            .map(|(name, value)| (*name, value.clone()))
            .collect();
        let Some(reach) = shader.reach.pixels(&values, width, height) else {
            return Err(fails(
                Some(filter.line),
                part,
                words::reach_unknown(width, height),
            ));
        };
        let params = filter
            .values
            .iter()
            .filter_map(|(name, value)| {
                Some(((*name).to_owned(), param(filter.declaration, name, value)?))
            })
            .collect();
        let piece = Piece::new(
            filter.declaration.name,
            Arc::from(shader.source.as_str()),
            reach,
            shader.reads,
            params,
        )
        .map_err(|e| fails(Some(filter.line), part, e.to_string()))?
        .with_time(shader.time)
        .with_feedback(shader.feedback);
        pieces.push(piece);
    }
    if pieces.is_empty() {
        return Ok(Spatial::None);
    }
    Chain::new(pieces).map(Spatial::Chain).map_err(|e| {
        fails(
            None,
            None,
            words::chain_refused(width, height, &e.to_string()),
        )
    })
}

/// The value a shader's piece reads for parameter `name` of the filter
/// `declaration` declares, set to `value`: a number as a float, a choice
/// as its word's place in the declared list. `None` for a file, which no
/// spatial filter takes.
fn param(declaration: &Declaration, name: &str, value: &vtlook::Value) -> Option<Param> {
    Some(match value {
        #[expect(
            clippy::cast_precision_loss,
            reason = "a vtlook's number holds at most 4 digits after the point"
        )]
        vtlook::Value::Number(n) => Param::Number(n.0 as f32 / Fixed::ONE as f32),
        vtlook::Value::Integer(n) => Param::Integer(i32::try_from(*n).ok()?),
        vtlook::Value::Color(c) => Param::Color(*c),
        vtlook::Value::Switch(b) => Param::Switch(*b),
        vtlook::Value::Choice(word) => {
            let Kind::Choice(words) = &declaration.param(name)?.kind else {
                return None;
            };
            Param::Choice(u32::try_from(words.iter().position(|w| w == word)?).ok()?)
        }
        vtlook::Value::File(_) => return None,
    })
}
