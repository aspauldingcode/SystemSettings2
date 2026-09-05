//! Rasterize one Trackpad.mov chapter to JPEG frames for the Slint proto.
//! Args: <movie> <chapter> <out-dir> [max-frames]

use std::env;
use std::ffi::{c_char, CString};
use std::io::{self, Write};
use std::process::ExitCode;

extern "C" {
    fn ss2_rasterize_trackpad_chapter(
        movie: *const c_char,
        chapter: *const c_char,
        out_dir: *const c_char,
        max_frames: i32,
    ) -> i32;
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    if args.len() < 4 {
        let _ = writeln!(
            io::stderr(),
            "usage: trackpad-demo <movie> <chapter> <out-dir> [max-frames]"
        );
        return ExitCode::from(2);
    }
    let max_frames: i32 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(8);
    let movie = CString::new(args[1].as_str()).unwrap();
    let chapter = CString::new(args[2].as_str()).unwrap();
    let out = CString::new(args[3].as_str()).unwrap();
    let rc = unsafe {
        ss2_rasterize_trackpad_chapter(movie.as_ptr(), chapter.as_ptr(), out.as_ptr(), max_frames)
    };
    ExitCode::from(rc.clamp(0, 255) as u8)
}
