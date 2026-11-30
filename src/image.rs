use std::{
    collections::HashMap,
    io::{self, Write},
};

use crate::art::{Canvas, Color, Viewport, WIDTH};

/// Write a nearest-neighbor crop, reusing a row buffer rather than allocating a full-size image.
pub fn write_png(
    canvas: &Canvas,
    view: Viewport,
    width: u32,
    height: u32,
    output: impl Write,
) -> io::Result<()> {
    if !(1..=8192).contains(&width)
        || !(1..=8192).contains(&height)
        || u64::from(width) * u64::from(height) > 16_777_216
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Choose an image up to 8192 pixels per side and 16 megapixels.",
        ));
    }
    let mut encoder = png::Encoder::new(output, width, height);
    let indexed = indexed_pixels(&canvas.pixels);
    let channels = if let Some((palette, _)) = &indexed {
        encoder.set_color(png::ColorType::Indexed);
        encoder.set_palette(palette.as_slice());
        1
    } else {
        encoder.set_color(png::ColorType::Rgb);
        3
    };
    encoder.set_compression(png::Compression::Fast);
    let mut writer = encoder.write_header()?;
    let mut stream = writer.stream_writer()?;
    let columns: Vec<_> = (0..width)
        .map(|x| (view.x as u32 + x * view.w as u32 / width) as usize)
        .collect();
    let mut row = vec![0; width as usize * channels];
    let mut previous = None;
    for y in 0..height {
        let source_y = (view.y as u32 + y * view.h as u32 / height) as usize;
        if previous != Some(source_y) {
            let start = source_y * WIDTH as usize;
            if let Some((_, indices)) = &indexed {
                for (pixel, &x) in row.iter_mut().zip(&columns) {
                    *pixel = indices[start + x];
                }
            } else {
                for (pixel, &x) in row.as_chunks_mut::<3>().0.iter_mut().zip(&columns) {
                    let bytes = canvas.pixels[start + x].to_be_bytes();
                    pixel.copy_from_slice(&bytes[1..]);
                }
            }
            previous = Some(source_y);
        }
        stream.write_all(&row)?;
    }
    stream.finish()?;
    writer.finish()?;
    Ok(())
}

fn indexed_pixels(pixels: &[Color]) -> Option<(Vec<u8>, Vec<u8>)> {
    let mut colors = HashMap::new();
    let mut palette = Vec::new();
    let mut indices = Vec::with_capacity(pixels.len());
    for &color in pixels {
        if let Some(&index) = colors.get(&color) {
            indices.push(index);
        } else {
            let index = u8::try_from(colors.len()).ok()?;
            colors.insert(color, index);
            palette.extend_from_slice(&color.to_be_bytes()[1..]);
            indices.push(index);
        }
    }
    Some((palette, indices))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn full_color_images_have_an_rgb_fallback() {
        let mut canvas = Canvas {
            pixels: vec![0; (crate::art::HEIGHT * WIDTH) as usize],
        };
        for (index, pixel) in canvas.pixels.iter_mut().take(257).enumerate() {
            *pixel = index as u32;
        }
        let mut bytes = Vec::new();
        write_png(&canvas, Viewport::FULL, 256, 144, &mut bytes).unwrap();
        let reader = png::Decoder::new(Cursor::new(bytes)).read_info().unwrap();
        assert_eq!(reader.info().color_type, png::ColorType::Rgb);
    }

    #[test]
    fn png_keeps_correct_channel_order_and_uses_nearest_neighbor() {
        let mut canvas = Canvas {
            pixels: vec![0; (crate::art::HEIGHT * WIDTH) as usize],
        };
        canvas.pixels[2 + WIDTH as usize] = 0x123456;
        canvas.pixels[3 + WIDTH as usize] = 0xaabbcc;
        let view = Viewport {
            x: 2,
            y: 1,
            w: 2,
            h: 1,
        };
        let mut bytes = Vec::new();
        write_png(&canvas, view, 4, 1, &mut bytes).unwrap();
        let mut decoder = png::Decoder::new(Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::EXPAND);
        let mut reader = decoder.read_info().unwrap();
        let mut decoded = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut decoded).unwrap();
        assert_eq!((info.width, info.height), (4, 1));
        assert_eq!(
            decoded,
            [
                0x12, 0x34, 0x56, 0x12, 0x34, 0x56, 0xaa, 0xbb, 0xcc, 0xaa, 0xbb, 0xcc
            ]
        );
    }
}
