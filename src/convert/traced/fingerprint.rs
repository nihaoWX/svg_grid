//! Shape fingerprint and its feeding helpers (FNV-1a over normalised geometry).

use crate::convert::path::segments;

use super::report::BBox;
use super::QUANT;

/// A 64-bit FNV-1a over the normalised command/point sequence. The hash only
/// groups equal shapes; a collision merely merges two clusters.
pub(super) fn fingerprint(paths: &[&str], bbox: BBox) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |value: i64| {
        for byte in value.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };

    for d in paths {
        let Ok(segments) = segments(d) else {
            continue;
        };
        let mut current = (0.0f32, 0.0f32);
        let mut start = (0.0f32, 0.0f32);
        let mut previous_cubic: Option<(f32, f32)> = None;
        let mut previous_quad: Option<(f32, f32)> = None;
        for (command, args) in segments {
            feed(i64::from(command));
            match command {
                b'M' | b'm' => {
                    if command == b'm' {
                        current = (current.0 + args[0], current.1 + args[1]);
                    } else {
                        current = (args[0], args[1]);
                    }
                    start = current;
                    feed_point(&mut feed, current, bbox);
                    previous_cubic = None;
                    previous_quad = None;
                }
                b'L' | b'l' => {
                    let point = if command == b'l' {
                        (current.0 + args[0], current.1 + args[1])
                    } else {
                        (args[0], args[1])
                    };
                    current = point;
                    feed_point(&mut feed, point, bbox);
                    previous_cubic = None;
                    previous_quad = None;
                }
                b'H' | b'h' => {
                    let x = if command == b'h' {
                        current.0 + args[0]
                    } else {
                        args[0]
                    };
                    current = (x, current.1);
                    feed_point(&mut feed, current, bbox);
                    previous_cubic = None;
                    previous_quad = None;
                }
                b'V' | b'v' => {
                    let y = if command == b'v' {
                        current.1 + args[0]
                    } else {
                        args[0]
                    };
                    current = (current.0, y);
                    feed_point(&mut feed, current, bbox);
                    previous_cubic = None;
                    previous_quad = None;
                }
                b'C' | b'c' | b'S' | b's' | b'Q' | b'q' | b'T' | b't' => {
                    let relative = command.is_ascii_lowercase();
                    let offset = |x: f32, y: f32| {
                        if relative {
                            (current.0 + x, current.1 + y)
                        } else {
                            (x, y)
                        }
                    };
                    let (control1, control2, end) = match command {
                        b'C' | b'c' => (
                            offset(args[0], args[1]),
                            offset(args[2], args[3]),
                            offset(args[4], args[5]),
                        ),
                        b'S' | b's' => {
                            let control1 = previous_cubic
                                .map(|previous| {
                                    (2.0 * current.0 - previous.0, 2.0 * current.1 - previous.1)
                                })
                                .unwrap_or(current);
                            (control1, offset(args[0], args[1]), offset(args[2], args[3]))
                        }
                        b'Q' | b'q' => {
                            let control = offset(args[0], args[1]);
                            (control, control, offset(args[2], args[3]))
                        }
                        _ => {
                            let control = previous_quad
                                .map(|previous| {
                                    (2.0 * current.0 - previous.0, 2.0 * current.1 - previous.1)
                                })
                                .unwrap_or(current);
                            (control, control, offset(args[0], args[1]))
                        }
                    };
                    feed_point(&mut feed, control1, bbox);
                    feed_point(&mut feed, control2, bbox);
                    feed_point(&mut feed, end, bbox);
                    if matches!(command, b'C' | b'c' | b'S' | b's') {
                        previous_cubic = Some(control2);
                        previous_quad = None;
                    } else {
                        previous_quad = Some(control1);
                        previous_cubic = None;
                    }
                    current = end;
                }
                b'A' | b'a' => {
                    let end = if command == b'a' {
                        (current.0 + args[5], current.1 + args[6])
                    } else {
                        (args[5], args[6])
                    };
                    // Arc radii are included as raw values: arc-outlined fonts are
                    // rare, and an exact repeat still matches. The endpoint keeps
                    // translation/scale normalisation meaningful.
                    feed((args[0] * QUANT) as i64);
                    feed((args[1] * QUANT) as i64);
                    feed((args[2] * QUANT) as i64);
                    feed(i64::from(args[3] != 0.0));
                    feed(i64::from(args[4] != 0.0));
                    feed_point(&mut feed, end, bbox);
                    current = end;
                    previous_cubic = None;
                    previous_quad = None;
                }
                b'Z' | b'z' => {
                    current = start;
                    previous_cubic = None;
                    previous_quad = None;
                }
                _ => {}
            }
        }
    }
    hash
}

fn feed_point(feed: &mut impl FnMut(i64), point: (f32, f32), bbox: BBox) {
    feed(((point.0 - bbox.x) / bbox.w * QUANT).round() as i64);
    feed(((point.1 - bbox.y) / bbox.h * QUANT).round() as i64);
}
