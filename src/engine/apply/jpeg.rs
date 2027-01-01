// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

//! The bytes after a JPEG's end-of-image marker, where a Motion Photo stores its video.

const SOI: u8 = 0xD8;
const EOI: u8 = 0xD9;
const SOS: u8 = 0xDA;

/// The bytes after the image's EOI marker, which are empty for a plain JPEG; `None` when the
/// bytes are not a well-formed JPEG.
pub fn trailer(bytes: &[u8]) -> Option<&[u8]> {
    if bytes.get(..2)? != [0xFF, SOI] {
        return None;
    }
    let mut position = 2;
    loop {
        position = next_marker(bytes, position)?;
        let marker = *bytes.get(position + 1)?;
        match marker {
            EOI => return bytes.get(position + 2..),
            0x01 | 0xD0..=0xD7 => position += 2,
            SOS => position = skip_scan(bytes, position + 2 + segment_length(bytes, position)?)?,
            _ => position += 2 + segment_length(bytes, position)?,
        }
    }
}

/// The position of the next marker's 0xFF, skipping fill bytes.
fn next_marker(bytes: &[u8], mut position: usize) -> Option<usize> {
    if *bytes.get(position)? != 0xFF {
        return None;
    }
    while *bytes.get(position + 1)? == 0xFF {
        position += 1;
    }
    Some(position)
}

fn segment_length(bytes: &[u8], marker: usize) -> Option<usize> {
    let high = *bytes.get(marker + 2)?;
    let low = *bytes.get(marker + 3)?;
    Some(usize::from(u16::from_be_bytes([high, low])))
}

/// The position of the first marker after entropy-coded data, where 0xFF is followed by a stuffed
/// zero or a restart marker.
fn skip_scan(bytes: &[u8], mut position: usize) -> Option<usize> {
    loop {
        if *bytes.get(position)? == 0xFF {
            match *bytes.get(position + 1)? {
                0x00 | 0xD0..=0xD7 | 0xFF => position += 1,
                _ => return Some(position),
            }
        }
        position += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jpeg(scan: &[u8]) -> Vec<u8> {
        let mut bytes = vec![0xFF, SOI, 0xFF, 0xE1, 0x00, 0x04, b'a', b'b'];
        bytes.extend([0xFF, SOS, 0x00, 0x03, 0x01]);
        bytes.extend(scan);
        bytes.extend([0xFF, EOI]);
        bytes
    }

    #[test]
    fn the_trailer_is_everything_after_the_image() {
        let plain = jpeg(&[0x12, 0xFF, 0x00, 0x34, 0xFF, 0xD3, 0x56]);
        let mut motion = plain.clone();
        motion.extend(b"ftypmp42\xFF\xD9video");
        let cases: [(&[u8], Option<&[u8]>); 4] = [
            (&plain, Some(b"")),
            (&motion, Some(b"ftypmp42\xFF\xD9video")),
            (b"\x89PNG", None),
            (&plain[..plain.len() - 2], None),
        ];
        for (bytes, expected) in cases {
            assert_eq!(trailer(bytes), expected);
        }
    }

    #[test]
    fn a_real_encoder_output_has_an_empty_trailer() {
        let image = image::DynamicImage::new_rgb8(16, 16);
        let mut bytes = std::io::Cursor::new(Vec::new());
        image
            .write_to(&mut bytes, image::ImageFormat::Jpeg)
            .unwrap();
        assert_eq!(trailer(bytes.get_ref()), Some(&b""[..]));
    }
}
