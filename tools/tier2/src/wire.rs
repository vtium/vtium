//! The wire option: each frame of a screen crosses the screen's codec
//! before it draws, as it will under the privilege split. The session's
//! encoder writes the terminal's frame into a screen file, the frame
//! message crosses as its 64 bytes, and the compositor's mirror reads both
//! back and gives the snapshot the screen is drawn from. A screen drawn
//! this way must match the same baseline as one drawn from the terminal
//! itself.
//!
//! Two parts stand in for the compositor's own, which later cards build:
//! the pictures a frame places are held in a store keyed by each
//! placement, and the overlay row, which the compositor draws from the
//! address a copy of the hovered link answers, is read from the terminal.
//! Every other part of the frame crosses.
//!
//! References:
//! - ADR-1400 D4, "The third slice's design": the screen's memory file, and one message for each frame.

use std::os::fd::AsFd;
use std::sync::Arc;

use vtium::head::mirror::{Mirror, Pictures, ScreenFile};
use vtium::term::Snapshot;
use vtium::term::wire::Encoder;
use vtium_session_protocol as protocol;
use vtium_term::images::FramePlacement;
use vtium_term::{Age, PointerShape, Terminal};

/// The compositor's pictures, as a stand-in: one entry for each placement
/// a frame names, so each keeps its own key, numbered from 1 as the
/// session names them.
#[derive(Default)]
struct Store(Vec<FramePlacement>);

impl Store {
    fn id(&mut self, p: &FramePlacement) -> u32 {
        let same = |q: &FramePlacement| {
            (q.key, q.image, q.frame, q.pixel_revision)
                == (p.key, p.image, p.frame, p.pixel_revision)
        };
        let at = match self.0.iter().position(same) {
            Some(at) => at,
            None => {
                self.0.push(p.clone());
                self.0.len().saturating_sub(1)
            }
        };
        u32::try_from(at.saturating_add(1)).unwrap_or(u32::MAX)
    }
}

impl Pictures for Store {
    fn picture(&self, id: u32) -> Option<&FramePlacement> {
        self.0.get(usize::try_from(id).ok()?.checked_sub(1)?)
    }
}

/// One screen's session encoder, its screen file as the compositor opens
/// it, and the compositor's mirror.
pub struct Wire {
    encoder: Encoder,
    file: ScreenFile,
    mirror: Mirror,
    store: Store,
}

impl Wire {
    /// The codec for `term`'s grid.
    pub fn new(term: &Terminal) -> Result<Wire, String> {
        let screen = term.screen();
        let side = |n: usize| u16::try_from(n).map_err(|_| format!("a grid side of {n}"));
        let layout = protocol::Layout {
            cols: side(screen.cols())?,
            rows: side(screen.rows())?,
        };
        let encoder = Encoder::new(layout).map_err(|e| format!("the screen file: {e}"))?;
        let fd = encoder
            .as_fd()
            .try_clone_to_owned()
            .map_err(|e| format!("the screen file: {e}"))?;
        let file = ScreenFile::open(fd, layout).map_err(|e| format!("the screen file: {e}"))?;
        Ok(Wire {
            encoder,
            file,
            mirror: Mirror::new(layout),
            store: Store::default(),
        })
    }

    /// Sends `term`'s frame, with the `above` rows of history above the
    /// screen that the renderer asks for, through the screen file and the
    /// frame message, and gives the snapshot the mirror builds from them,
    /// the mirror's age after it, and the pointer's shape the frame names.
    pub fn cross(
        &mut self,
        term: &mut Terminal,
        above: usize,
    ) -> Result<(Arc<Snapshot>, Age, PointerShape), String> {
        self.encoder.reach(above);
        self.mirror.ask_rows_above(above);
        let store = &mut self.store;
        let frame = self
            .encoder
            .write(term, None, &mut |p| store.id(p))
            .map_err(|e| format!("the session's encoder: {e}"))?;
        let bytes = protocol::FromSession::Frame(frame).encode();
        let frame = match protocol::FromSession::decode(&bytes) {
            Ok(protocol::FromSession::Frame(frame)) => frame,
            other => return Err(format!("the frame message read back as {other:?}")),
        };
        self.mirror
            .read(&self.file, &frame, &self.store)
            .map_err(|e| format!("the mirror refused the frame: {e}"))?;
        let overlay = {
            let f = term.screen().frame(term.palette(), Age::NEVER);
            f.overlay().map(|o| (o.row, o.uri.to_owned()))
        };
        self.mirror.set_overlay(overlay);
        let (snapshot, age) = self.mirror.snapshot();
        Ok((snapshot, age, self.mirror.pointer()))
    }
}
