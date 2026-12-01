//! Tajima DST. Record encoding and header ported from pyembroidery's DstWriter
//! (MIT License, Copyright (c) 2018 Tatarize).

use super::{Cmd, ExportOptions, Op, StreamOptions, commands, stream_bounds};
use crate::design::Design;

pub fn stream(d: &Design) -> Vec<Cmd> {
    stream_with(d, &ExportOptions::default())
}

pub fn stream_with(d: &Design, opt: &ExportOptions) -> Vec<Cmd> {
    commands(d, &StreamOptions::new(opt, 121.0))
}

pub fn write_dst(d: &Design) -> Vec<u8> {
    write_dst_with(d, &ExportOptions::default())
}

pub fn write_dst_with(d: &Design, opt: &ExportOptions) -> Vec<u8> {
    dst_from_stream_with(&d.name, &stream_with(d, opt), opt.force_trim)
}

/// Largest per-axis step a DST record can encode.
pub const MAX_STEP: i64 = 121;

fn encode_record(x: i64, y: i64, op: Op) -> [u8; 3] {
    assert!(
        x.abs() <= MAX_STEP && y.abs() <= MAX_STEP,
        "DST step ({x}, {y}) out of range"
    );
    let (mut x, mut y) = (x, -y);
    let (mut b0, mut b1, mut b2) = (0u8, 0u8, 0u8);
    match op {
        Op::Stitch | Op::Jump => {
            if op == Op::Jump {
                b2 |= 0x80;
            }
            b2 |= 0x03;
            if x > 40 {
                b2 |= 0x04;
                x -= 81;
            }
            if x < -40 {
                b2 |= 0x08;
                x += 81;
            }
            if x > 13 {
                b1 |= 0x04;
                x -= 27;
            }
            if x < -13 {
                b1 |= 0x08;
                x += 27;
            }
            if x > 4 {
                b0 |= 0x04;
                x -= 9;
            }
            if x < -4 {
                b0 |= 0x08;
                x += 9;
            }
            if x > 1 {
                b1 |= 0x01;
                x -= 3;
            }
            if x < -1 {
                b1 |= 0x02;
                x += 3;
            }
            if x > 0 {
                b0 |= 0x01;
                x -= 1;
            }
            if x < 0 {
                b0 |= 0x02;
                x += 1;
            }
            debug_assert_eq!(x, 0);
            if y > 40 {
                b2 |= 0x20;
                y -= 81;
            }
            if y < -40 {
                b2 |= 0x10;
                y += 81;
            }
            if y > 13 {
                b1 |= 0x20;
                y -= 27;
            }
            if y < -13 {
                b1 |= 0x10;
                y += 27;
            }
            if y > 4 {
                b0 |= 0x20;
                y -= 9;
            }
            if y < -4 {
                b0 |= 0x10;
                y += 9;
            }
            if y > 1 {
                b1 |= 0x80;
                y -= 3;
            }
            if y < -1 {
                b1 |= 0x40;
                y += 3;
            }
            if y > 0 {
                b0 |= 0x80;
                y -= 1;
            }
            if y < 0 {
                b0 |= 0x40;
                y += 1;
            }
            debug_assert_eq!(y, 0);
        }
        Op::ColorChange => b2 = 0b1100_0011,
        Op::End => b2 = 0b1111_0011,
        Op::Trim => unreachable!("trims are written as jump sequences"),
    }
    [b0, b1, b2]
}

pub fn dst_from_stream(name: &str, cmds: &[Cmd]) -> Vec<u8> {
    dst_from_stream_with(name, cmds, false)
}

/// The jumps a cut is written as: three small ones that come back to the
/// same spot (Tajima's), or with `force` eight small ones and then one as
/// long as a record goes, out and back, for a machine that only cuts a
/// long jump (Poolin's).
pub fn trim_records(force: bool) -> Vec<(i64, i64)> {
    if force {
        let mut v = Vec::new();
        for _ in 0..4 {
            v.push((2, 2));
            v.push((-2, -2));
        }
        v.push((0, -MAX_STEP));
        v.push((0, MAX_STEP));
        v
    } else {
        vec![(2, 2), (-4, -4), (2, 2)]
    }
}

pub fn dst_from_stream_with(name: &str, cmds: &[Cmd], force_trim: bool) -> Vec<u8> {
    let cut = trim_records(force_trim);
    let mut f: Vec<u8> = Vec::with_capacity(512 + cmds.len() * 3 + 16);
    let b = stream_bounds(cmds);
    let colors = cmds.iter().filter(|c| c.op == Op::ColorChange).count();
    // The label is a fixed 16 characters: a longer one would push every
    // later field off the offset readers expect it at.
    let name: String = name
        .chars()
        .filter(|c| c.is_ascii() && !c.is_ascii_control())
        .take(16)
        .collect();
    let mut h = String::new();
    h += &format!("LA:{name:<16}\r");
    // Records written: a trim is three jumps.
    let records = cmds.len() + (cut.len() - 1) * cmds.iter().filter(|c| c.op == Op::Trim).count();
    h += &format!("ST:{records:7}\r");
    h += &format!("CO:{colors:3}\r");
    h += &format!("+X:{:5}\r", b.max.x.abs() as i64);
    h += &format!("-X:{:5}\r", b.min.x.abs() as i64);
    h += &format!("+Y:{:5}\r", b.max.y.abs() as i64);
    h += &format!("-Y:{:5}\r", b.min.y.abs() as i64);
    let (ax, ay) = cmds
        .last()
        .map(|c| (c.x as i64, -(c.y as i64)))
        .unwrap_or((0, 0));
    h += &if ax >= 0 {
        format!("AX:+{ax:5}\r")
    } else {
        format!("AX:-{:5}\r", ax.abs())
    };
    h += &if ay >= 0 {
        format!("AY:+{ay:5}\r")
    } else {
        format!("AY:-{:5}\r", ay.abs())
    };
    h += &format!("MX:+{:5}\r", 0);
    h += &format!("MY:+{:5}\r", 0);
    h += &format!("PD:{:>6}\r", "******");
    f.extend_from_slice(h.as_bytes());
    f.push(0x1A);
    f.resize(512, 0x20);

    let (mut xx, mut yy) = (0i64, 0i64);
    for c in cmds {
        let dx = c.x.round() as i64 - xx;
        let dy = c.y.round() as i64 - yy;
        xx += dx;
        yy += dy;
        if c.op == Op::Trim {
            // Jumps that return to the same spot read as a trim.
            for &(x, y) in &cut {
                f.extend_from_slice(&encode_record(x, y, Op::Jump));
            }
        } else {
            f.extend_from_slice(&encode_record(dx, dy, c.op));
        }
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_forced_trim_is_a_long_jump_out_and_back_and_the_header_counts_it() {
        let c = |x: f64, op| Cmd { x, y: 0.0, op };
        let cmds = [c(0.0, Op::Stitch), c(10.0, Op::Stitch), c(10.0, Op::Trim), c(40.0, Op::Jump), c(40.0, Op::End)];
        let plain = dst_from_stream_with("t", &cmds, false);
        let forced = dst_from_stream_with("t", &cmds, true);
        assert_eq!((plain.len() - 512) / 3, 4 + 3);
        assert_eq!((forced.len() - 512) / 3, 4 + 10);
        assert!(String::from_utf8_lossy(&forced[..512]).contains("ST:     14"));
        // Every record of the cut is a jump, one of them a full 12.1 mm, and
        // they come back to where they began.
        let cut = trim_records(true);
        assert!(cut.iter().any(|&(_, y)| y.abs() == MAX_STEP));
        assert_eq!(cut.iter().fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1)), (0, 0));
        for k in 0..10 {
            let r = &forced[512 + 3 * (2 + k)..512 + 3 * (3 + k)];
            assert_eq!(r[2] & 0x83, 0x83, "record {k} is a jump");
        }
    }

    #[test]
    fn a_long_name_keeps_the_header_fields_in_place() {
        let cmds = [
            Cmd {
                x: 10.0,
                y: 0.0,
                op: Op::Stitch,
            },
            Cmd {
                x: 10.0,
                y: 0.0,
                op: Op::Trim,
            },
            Cmd {
                x: 10.0,
                y: 0.0,
                op: Op::End,
            },
        ];
        let short = dst_from_stream("logo", &cmds);
        let long = dst_from_stream("company-logo-final-v2-really", &cmds);
        assert_eq!(&long[..19], b"LA:company-logo-fin");
        // Everything after the 16-character label sits where it always does.
        assert_eq!(long[19..], short[19..]);
        assert_eq!(&long[20..31], b"ST:      5\r");
        assert_eq!(long.len(), 512 + 5 * 3);
    }
}
