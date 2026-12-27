//! PNG files for finished pictures.

use crate::raster::Picture;

/// Encodes straight RGBA as a PNG.
pub fn encode_png(p: &Picture, compression: png::Compression) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, p.width, p.height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(compression);
        let mut w = enc.write_header().map_err(|e| e.to_string())?;
        w.write_image_data(&p.rgba).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

/// Decodes a PNG into straight RGBA.
pub fn decode_png(bytes: &[u8]) -> Result<Picture, String> {
    let img = crate::minecraft::assets::read_png(bytes)?;
    let rgba = img.argb.iter().flat_map(|&c| [(c >> 16) as u8, (c >> 8) as u8, c as u8, (c >> 24) as u8]).collect();
    Ok(Picture { width: img.width as u32, height: img.height as u32, rgba })
}
