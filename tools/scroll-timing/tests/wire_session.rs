//! The wire way's session process as the binary runs it: a process of its
//! own, its end of the socket on its standard input, its report on its
//! standard output.

use std::io::BufReader;
use std::path::Path;

use vtium_scroll_timing::Geometry;
use vtium_scroll_timing::wire::{self, Compositor};

#[test]
fn the_session_process_serves_frames_until_the_compositor_closes() {
    let g = Geometry {
        width: 320,
        height: 100,
        cell_width: 8,
        cell_height: 16,
    };
    let exe = Path::new(env!("CARGO_BIN_EXE_scroll-timing"));
    let (link, mut child) = wire::spawn(exe, g, 2).unwrap();
    let mut c = Compositor::new(link, g).unwrap();
    c.open().unwrap();
    for frame in 0..4 {
        let (_, _, p) = c.take().unwrap();
        assert_eq!(u32::from(p.rows), g.rows(), "frame {frame}");
        c.drawn().unwrap();
    }
    drop(c);
    let out = child.stdout.take().unwrap();
    let report = wire::read_report(BufReader::new(out)).unwrap();
    assert!(child.wait().unwrap().success());
    assert_eq!(report.len(), 4);
}
