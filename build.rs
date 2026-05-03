use std::fs;
use std::path::{Path, PathBuf};

/// Generate ICO files with simple distinguishable shapes if they don't already exist.
/// ON icon: filled bright circle
/// OFF icon: dim outlined circle
fn main() {
    let out_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());

    // Generate icon files
    let on_path = out_dir.join("resources").join("numlock_on.ico");
    let off_path = out_dir.join("resources").join("numlock_off.ico");

    if !on_path.exists() {
        generate_ico(&on_path, IconStyle::On);
        println!("cargo:warning=Generated {}", on_path.display());
    }
    if !off_path.exists() {
        generate_ico(&off_path, IconStyle::Off);
        println!("cargo:warning=Generated {}", off_path.display());
    }

    // Compile the resource file
    embed_resource::compile("resources/app.rc", embed_resource::NONE)
        .manifest_optional()
        .unwrap();
}

#[derive(Clone, Copy)]
enum IconStyle {
    On,
    Off,
}

/// Icon sizes to include (matching the PRD requirement)
const ICON_SIZES: &[u32] = &[16, 20, 24, 32, 40, 48];

fn generate_ico(path: &Path, style: IconStyle) {
    let mut data: Vec<u8> = Vec::new();

    // --- ICO header ---
    // reserved (0), type (1 = ICO), count
    let count = ICON_SIZES.len() as u16;
    data.extend(&0u16.to_le_bytes()); // reserved
    data.extend(&1u16.to_le_bytes()); // type = ICO
    data.extend(&count.to_le_bytes()); // count

    // We'll write directory entries later; track positions
    let dir_offset = data.len();
    // Reserve space for N directory entries (16 bytes each)
    for _ in 0..count {
        data.extend(&[0u8; 16]);
    }

    // --- Generate image data for each size ---
    let mut image_offsets: Vec<(u32, u32)> = Vec::new(); // (offset, size)

    for &size in ICON_SIZES {
        let image_data = match style {
            IconStyle::On => make_on_image(size),
            IconStyle::Off => make_off_image(size),
        };

        let offset = data.len() as u32;
        let sz = image_data.len() as u32;

        data.extend(&image_data);
        image_offsets.push((offset, sz));
    }

    // --- Write directory entries ---
    for (i, (&size, &(offset, sz))) in ICON_SIZES.iter().zip(image_offsets.iter()).enumerate() {
        let entry_offset = dir_offset + i * 16;
        let width: u8 = if size < 256 { size as u8 } else { 0 };
        let height: u8 = if size < 256 { size as u8 } else { 0 };

        data[entry_offset] = width;
        data[entry_offset + 1] = height;
        data[entry_offset + 2] = 0; // colors
        data[entry_offset + 3] = 0; // reserved
        data[entry_offset + 4..entry_offset + 6].copy_from_slice(&1u16.to_le_bytes()); // planes
        data[entry_offset + 6..entry_offset + 8].copy_from_slice(&32u16.to_le_bytes()); // bpp
        data[entry_offset + 8..entry_offset + 12].copy_from_slice(&sz.to_le_bytes());
        data[entry_offset + 12..entry_offset + 16].copy_from_slice(&offset.to_le_bytes());
    }

    fs::write(path, &data).expect("Failed to write icon file");
}

/// Create a BMP-compressed icon image for the ON state (filled bright circle)
fn make_on_image(size: u32) -> Vec<u8> {
    let w = size as i32;
    let h = size as i32;
    let _row_pitch = w as usize * 4;
    let and_pitch = (w as u32).div_ceil(32) * 4;

    // BITMAPINFOHEADER (40 bytes)
    let mut data = Vec::new();
    // biSize
    data.extend(&40u32.to_le_bytes());
    // biWidth
    data.extend(&w.to_le_bytes());
    // biHeight = 2 * h (XOR + AND masks)
    data.extend(&(2 * h).to_le_bytes());
    // biPlanes
    data.extend(&1u16.to_le_bytes());
    // biBitCount
    data.extend(&32u16.to_le_bytes());
    // biCompression
    data.extend(&0u32.to_le_bytes()); // BI_RGB
                                      // biSizeImage
    data.extend(&0u32.to_le_bytes());
    // biXPelsPerMeter
    data.extend(&0i32.to_le_bytes());
    // biYPelsPerMeter
    data.extend(&0i32.to_le_bytes());
    // biClrUsed
    data.extend(&0u32.to_le_bytes());
    // biClrImportant
    data.extend(&0u32.to_le_bytes());

    // XOR mask: bottom-up BGRA pixels
    let cx = w as f64 / 2.0;
    let cy = h as f64 / 2.0;
    let radius = (w as f64 / 2.0) - 1.0;
    let radius2 = radius * radius;

    for y in (0..h).rev() {
        for x in 0..w {
            let dx = x as f64 - cx;
            let dy = y as f64 - cy;
            let dist2 = dx * dx + dy * dy;
            if dist2 <= radius2 {
                // Inside circle: bright green-blue
                data.extend(&[0x00, 0xCC, 0x44, 0xFF]); // BGRA: B=0, G=204, R=68, A=255
            } else {
                // Outside: transparent
                data.extend(&[0x00, 0x00, 0x00, 0x00]); // BGRA: all zero, A=0
            }
        }
    }

    // AND mask: all zeros (alpha channel handles transparency)
    data.extend(std::iter::repeat_n(0u8, (and_pitch * h as u32) as usize));

    data
}

/// Create a BMP-compressed icon image for the OFF state (dim outlined circle)
fn make_off_image(size: u32) -> Vec<u8> {
    let w = size as i32;
    let h = size as i32;
    let _row_pitch = w as usize * 4;
    let and_pitch = (w as u32).div_ceil(32) * 4;

    // BITMAPINFOHEADER (40 bytes)
    let mut data = Vec::new();
    data.extend(&40u32.to_le_bytes());
    data.extend(&w.to_le_bytes());
    data.extend(&(2 * h).to_le_bytes());
    data.extend(&1u16.to_le_bytes());
    data.extend(&32u16.to_le_bytes());
    data.extend(&0u32.to_le_bytes()); // BI_RGB
    data.extend(&0u32.to_le_bytes());
    data.extend(&0i32.to_le_bytes());
    data.extend(&0i32.to_le_bytes());
    data.extend(&0u32.to_le_bytes());
    data.extend(&0u32.to_le_bytes());

    // XOR mask: bottom-up BGRA pixels
    let cx = w as f64 / 2.0;
    let cy = h as f64 / 2.0;
    let inner_r = (w as f64 / 2.0) - 2.5;
    let outer_r = (w as f64 / 2.0) - 0.5;
    let inner_r2 = inner_r * inner_r;
    let outer_r2 = outer_r * outer_r;

    for y in (0..h).rev() {
        for x in 0..w {
            let dx = x as f64 - cx;
            let dy = y as f64 - cy;
            let dist2 = dx * dx + dy * dy;
            if dist2 >= inner_r2 && dist2 <= outer_r2 {
                // Ring: dim gray
                data.extend(&[0x88, 0x88, 0x88, 0xFF]); // BGRA: B=0x88, G=0x88, R=0x88, A=255
            } else {
                // Outside or inside hole: transparent
                data.extend(&[0x00, 0x00, 0x00, 0x00]);
            }
        }
    }

    // AND mask: all zeros
    data.extend(std::iter::repeat_n(0u8, (and_pitch * h as u32) as usize));

    data
}
