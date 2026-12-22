//! Turns the embedded PNG files into bitmaps.

use std::{ffi::c_void, io::Cursor, ptr};

use winsafe::{AnyResult, BITMAPINFO, GetLastError, HBITMAP, SysResult, guard::DeleteObjectGuard};

// WinSafe does not wrap this function. Menus only respect transparency in this kind of bitmap.
#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateDIBSection(
        hdc: *mut c_void,
        info: *const BITMAPINFO,
        usage: u32,
        bits: *mut *mut u8,
        section: *mut c_void,
        offset: u32,
    ) -> *mut c_void;
}

/// Decodes a PNG with an alpha channel and scales it to `size` x `size` pixels.
///
/// With `on_white`, transparent areas become white. Otherwise the bitmap keeps its transparency.
pub fn load(png: &[u8], size: i32, on_white: bool) -> AnyResult<DeleteObjectGuard<HBITMAP>> {
    let mut reader = png::Decoder::new(Cursor::new(png)).read_info()?;
    let mut rgba = vec![0; reader.output_buffer_size().ok_or("image is too large")?];
    let info = reader.next_frame(&mut rgba)?;
    if (info.color_type, info.bit_depth) != (png::ColorType::Rgba, png::BitDepth::Eight) {
        return Err("expected an 8-bit RGBA image".into());
    }

    let bgra = scale(
        &rgba,
        (info.width as usize, info.height as usize),
        usize::try_from(size)?,
        on_white,
    );
    Ok(create_bitmap(&bgra, size)?)
}

/// Creates a bitmap of `size` x `size` BGRA pixels.
fn create_bitmap(bgra: &[u8], size: i32) -> SysResult<DeleteObjectGuard<HBITMAP>> {
    let mut info = BITMAPINFO::default();
    info.bmiHeader.biWidth = size;
    info.bmiHeader.biHeight = -size; // negative: the first row is at the top
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;

    assert_eq!(bgra.len(), size as usize * size as usize * 4);

    let mut bits = ptr::null_mut();
    // SAFETY: `info` describes exactly `bgra.len()` bytes, which Windows allocates and returns in `bits`.
    // The guard is the only owner of the new bitmap.
    unsafe {
        let handle = CreateDIBSection(ptr::null_mut(), &info, 0, &mut bits, ptr::null_mut(), 0);
        if handle.is_null() || bits.is_null() {
            return Err(GetLastError());
        }
        ptr::copy_nonoverlapping(bgra.as_ptr(), bits, bgra.len());
        Ok(DeleteObjectGuard::new(HBITMAP::from_ptr(handle)))
    }
}

/// Scales RGBA pixels to a square of premultiplied BGRA pixels, using a triangle filter.
fn scale(rgba: &[u8], (width, height): (usize, usize), size: usize, on_white: bool) -> Vec<u8> {
    let columns: Vec<_> = (0..size).map(|x| weights(x, size, width)).collect();
    let rows: Vec<_> = (0..size).map(|y| weights(y, size, height)).collect();

    let mut bgra = Vec::with_capacity(size * size * 4);
    for row in &rows {
        for column in &columns {
            let mut sum = [0.0_f32; 4]; // premultiplied blue, green, red, and alpha
            for &(y, weight_y) in row {
                for &(x, weight_x) in column {
                    let pixel = &rgba[(y * width + x) * 4..][..4];
                    let alpha = f32::from(pixel[3]) / 255.0 * weight_x * weight_y;
                    sum[0] += f32::from(pixel[2]) * alpha;
                    sum[1] += f32::from(pixel[1]) * alpha;
                    sum[2] += f32::from(pixel[0]) * alpha;
                    sum[3] += 255.0 * alpha;
                }
            }
            if on_white {
                let white = 255.0 - sum[3];
                sum = sum.map(|channel| channel + white);
            }
            // `as` saturates, so rounding errors cannot overflow.
            bgra.extend(sum.map(|channel| channel.round() as u8));
        }
    }
    bgra
}

/// Returns the source pixels that make up one target pixel, with weights that add up to 1.
fn weights(target: usize, target_len: usize, source_len: usize) -> Vec<(usize, f32)> {
    let ratio = source_len as f32 / target_len as f32;
    let radius = ratio.max(1.0);
    let center = (target as f32 + 0.5) * ratio - 0.5;
    let mut weights: Vec<_> = (0..source_len)
        .map(|index| (index, 1.0 - (index as f32 - center).abs() / radius))
        .filter(|&(_, weight)| weight > 0.0)
        .collect();
    let total: f32 = weights.iter().map(|&(_, weight)| weight).sum();
    for (_, weight) in &mut weights {
        *weight /= total;
    }
    weights
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_size_keeps_pixels() {
        let rgba = [
            10, 20, 30, 255, 1, 2, 3, 0, 40, 50, 60, 255, 70, 80, 90, 255,
        ];
        assert_eq!(
            scale(&rgba, (2, 2), 2, false),
            [
                30, 20, 10, 255, 0, 0, 0, 0, 60, 50, 40, 255, 90, 80, 70, 255
            ]
        );
        assert_eq!(scale(&rgba, (2, 2), 2, true)[4..8], [255, 255, 255, 255]);
    }

    #[test]
    fn plain_colours_survive_scaling() {
        let rgba = [200, 100, 50, 255].repeat(16);
        for size in [1, 3, 4, 9] {
            let scaled = scale(&rgba, (4, 4), size, false);
            assert_eq!(scaled, [50, 100, 200, 255].repeat(size * size));
        }
    }
}
