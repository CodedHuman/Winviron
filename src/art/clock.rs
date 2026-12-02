use super::{Canvas, HEIGHT, Moment, Viewport, WIDTH, mix};

const DIGITS: [[u8; 8]; 10] = [
    [14, 17, 17, 17, 17, 17, 17, 14],
    [4, 12, 4, 4, 4, 4, 4, 14],
    [14, 17, 1, 2, 4, 8, 16, 31],
    [30, 1, 1, 14, 1, 1, 17, 14],
    [2, 6, 10, 18, 18, 31, 2, 2],
    [31, 16, 16, 30, 1, 1, 17, 14],
    [6, 8, 16, 30, 17, 17, 17, 14],
    [31, 1, 2, 2, 4, 4, 8, 8],
    [14, 17, 17, 14, 17, 17, 17, 14],
    [14, 17, 17, 17, 15, 1, 2, 12],
];

pub(super) fn paint(c: &mut Canvas, time: Moment, view: Viewport) {
    const DAYS: [&str; 7] = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"];
    const MONTHS: [&str; 12] = [
        "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
    ];
    const W: i32 = 64;
    const H: i32 = 34;
    let top = view.y.clamp(0, HEIGHT);
    let left = view.x.clamp(0, WIDTH);
    let right = view.x.saturating_add(view.w).clamp(0, WIDTH);
    let bottom = view.y.saturating_add(view.h).clamp(0, HEIGHT);
    let width = right - left;
    let height = bottom - top;
    if width < W || height < H {
        return;
    }
    let margin = 15.min((width - W) / 2).min((height - H) / 2);
    let x = right - margin - W;
    let y = top + margin;
    let day = DAYS[usize::from(time.weekday) % DAYS.len()];
    let month = MONTHS[usize::from(time.month.saturating_sub(1)) % MONTHS.len()];
    let date = format!("{day} {:02} {month}", time.day % 100);
    let hour = (time.hour % 24) as u8;
    let minute = (time.minute % 60) as u8;

    // Build a single stencil so neighboring strokes share the same narrow shadow.
    let mut stencil = [0u64; H as usize];
    for (n, place) in [
        (hour / 10, 6),
        (hour % 10, 19),
        (minute / 10, 35),
        (minute % 10, 48),
    ] {
        for (row, bits) in DIGITS[n as usize].into_iter().enumerate() {
            for column in 0..5 {
                if bits & (16 >> column) != 0 {
                    let shape = 3u64 << (place + column * 2);
                    stencil[row * 2 + 2] |= shape;
                    stencil[row * 2 + 3] |= shape;
                }
            }
        }
    }
    stencil[7] |= 3 << 31;
    stencil[8] |= 3 << 31;
    stencil[12] |= 3 << 31;
    stencil[13] |= 3 << 31;
    for (index, letter) in date.bytes().enumerate() {
        for (row, bits) in caption(letter).into_iter().enumerate() {
            for column in 0..3 {
                if bits & (4 >> column) != 0 {
                    stencil[25 + row] |= 1 << (8 + index * 5 + column);
                }
            }
        }
    }
    for row in 1..stencil.len() - 1 {
        let glyphs = stencil[row];
        let edge = stencil[row - 1] | glyphs | stencil[row + 1];
        let outline = (edge | edge << 1 | edge >> 1) & !glyphs;
        for column in 0..W {
            let bit = 1u64 << column;
            if glyphs & bit != 0 {
                let color = if row < 20 { 0xffefda } else { 0xe5cbb0 };
                c.raster_rect(x + column, y + row as i32, 1, 1, color);
            } else if outline & bit != 0 {
                let pixel = &mut c.pixels[((y + row as i32) * WIDTH + x + column) as usize];
                *pixel = mix(*pixel, 0x151827, 204);
            }
        }
    }
    for dx in 0..36 {
        let pixel = &mut c.pixels[((y + 21) * WIDTH + x + 14 + dx) as usize];
        *pixel = mix(*pixel, 0xefd09e, (18 - (dx - 18).abs()) as u32 * 7);
    }
}

fn caption(letter: u8) -> [u8; 5] {
    match letter {
        b'0'..=b'9' => match letter {
            b'0' => [7, 5, 5, 5, 7],
            b'1' => [2, 6, 2, 2, 7],
            b'2' => [7, 1, 7, 4, 7],
            b'3' => [7, 1, 7, 1, 7],
            b'4' => [5, 5, 7, 1, 1],
            b'5' => [7, 4, 7, 1, 7],
            b'6' => [7, 4, 7, 5, 7],
            b'7' => [7, 1, 2, 2, 2],
            b'8' => [7, 5, 7, 5, 7],
            _ => [7, 5, 7, 1, 7],
        },
        b'A' => [2, 5, 7, 5, 5],
        b'B' => [6, 5, 6, 5, 6],
        b'C' => [3, 4, 4, 4, 3],
        b'D' => [6, 5, 5, 5, 6],
        b'E' => [7, 4, 6, 4, 7],
        b'F' => [7, 4, 6, 4, 4],
        b'G' => [3, 4, 5, 5, 3],
        b'H' => [5, 5, 7, 5, 5],
        b'I' => [7, 2, 2, 2, 7],
        b'J' => [1, 1, 1, 5, 2],
        b'L' => [4, 4, 4, 4, 7],
        b'M' => [5, 7, 7, 5, 5],
        b'N' => [5, 7, 7, 7, 5],
        b'O' => [2, 5, 5, 5, 2],
        b'P' => [6, 5, 6, 4, 4],
        b'R' => [6, 5, 6, 5, 5],
        b'S' => [3, 4, 2, 1, 6],
        b'T' => [7, 2, 2, 2, 2],
        b'U' => [5, 5, 5, 5, 2],
        b'V' => [5, 5, 5, 5, 2],
        b'W' => [5, 5, 7, 7, 5],
        b'Y' => [5, 5, 2, 2, 2],
        _ => [0; 5],
    }
}
