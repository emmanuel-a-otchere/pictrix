const COLORANTS: [[f32; 3]; 3] = [
    [0.673_424_1, 0.165_641_1, 0.125_128_6],
    [0.279_017_7, 0.675_340_2, 0.045_637_7],
    [-0.001_930_0, 0.029_978_4, 0.797_333],
];

fn fixed(value: f32) -> [u8; 4] {
    ((value as f64 * 65_536.0).round() as i32).to_be_bytes()
}

fn fixed_value(value: f32) -> f32 {
    (value * 65_536.0).round() / 65_536.0
}

fn pad(data: &mut Vec<u8>) {
    while data.len() % 4 != 0 {
        data.push(0);
    }
}

fn description_tag(text: &str) -> Vec<u8> {
    let mut data = Vec::new();
    data.extend_from_slice(b"desc");
    data.extend_from_slice(&[0; 4]);
    data.extend_from_slice(&(text.len() as u32 + 1).to_be_bytes());
    data.extend_from_slice(text.as_bytes());
    data.push(0);
    data.extend_from_slice(&[0; 8]);
    data.extend_from_slice(&[0; 2 + 1 + 67]);
    pad(&mut data);
    data
}

fn text_tag(text: &str) -> Vec<u8> {
    let mut data = Vec::new();
    data.extend_from_slice(b"text");
    data.extend_from_slice(&[0; 4]);
    data.extend_from_slice(text.as_bytes());
    data.push(0);
    pad(&mut data);
    data
}

fn xyz_tag(xyz: [f32; 3]) -> Vec<u8> {
    let mut data = Vec::with_capacity(20);
    data.extend_from_slice(b"XYZ ");
    data.extend_from_slice(&[0; 4]);
    for value in xyz {
        data.extend_from_slice(&fixed(value));
    }
    data
}

fn linear_curve_tag() -> Vec<u8> {
    let mut data = Vec::with_capacity(12);
    data.extend_from_slice(b"curv");
    data.extend_from_slice(&[0; 4]);
    data.extend_from_slice(&0u32.to_be_bytes());
    data
}

fn colorants() -> [[f32; 3]; 3] {
    COLORANTS.map(|row| row.map(fixed_value))
}

pub(crate) fn linear_rec2020() -> Vec<u8> {
    let matrix = colorants();
    let tags = vec![
        (*b"desc", description_tag("Linear Rec.2020")),
        (*b"cprt", text_tag("No copyright, use freely")),
        (*b"wtpt", xyz_tag([0.9642, 1.0, 0.8249])),
        (
            *b"rXYZ",
            xyz_tag([matrix[0][0], matrix[1][0], matrix[2][0]]),
        ),
        (
            *b"gXYZ",
            xyz_tag([matrix[0][1], matrix[1][1], matrix[2][1]]),
        ),
        (
            *b"bXYZ",
            xyz_tag([matrix[0][2], matrix[1][2], matrix[2][2]]),
        ),
        (*b"rTRC", linear_curve_tag()),
        (*b"gTRC", linear_curve_tag()),
        (*b"bTRC", linear_curve_tag()),
    ];
    let table_size = 128 + 4 + tags.len() * 12;
    let mut offsets = Vec::with_capacity(tags.len());
    let mut cursor = table_size;
    for (_, data) in &tags {
        cursor = (cursor + 3) & !3;
        offsets.push(cursor);
        cursor += data.len();
    }
    let profile_size = cursor;
    let mut profile = vec![0u8; table_size];
    profile[0..4].copy_from_slice(&(profile_size as u32).to_be_bytes());
    profile[8..12].copy_from_slice(&0x0210_0000u32.to_be_bytes());
    profile[12..16].copy_from_slice(b"mntr");
    profile[16..20].copy_from_slice(b"RGB ");
    profile[20..24].copy_from_slice(b"XYZ ");
    profile[24..26].copy_from_slice(&2026u16.to_be_bytes());
    profile[26..28].copy_from_slice(&1u16.to_be_bytes());
    profile[28..30].copy_from_slice(&1u16.to_be_bytes());
    profile[36..40].copy_from_slice(b"acsp");
    profile[40..44].copy_from_slice(b"APPL");
    profile[68..72].copy_from_slice(&fixed(0.9642));
    profile[72..76].copy_from_slice(&fixed(1.0));
    profile[76..80].copy_from_slice(&fixed(0.8249));
    profile[80..84].copy_from_slice(b"AuRw");
    profile[128..132].copy_from_slice(&(tags.len() as u32).to_be_bytes());
    for (index, ((signature, data), offset)) in tags.iter().zip(&offsets).enumerate() {
        let base = 132 + index * 12;
        profile[base..base + 4].copy_from_slice(signature);
        profile[base + 4..base + 8].copy_from_slice(&(*offset as u32).to_be_bytes());
        profile[base + 8..base + 12].copy_from_slice(&(data.len() as u32).to_be_bytes());
    }
    for ((_, data), offset) in tags.iter().zip(offsets) {
        while profile.len() < offset {
            profile.push(0);
        }
        profile.extend_from_slice(data);
    }
    profile
}

fn tag<'a>(profile: &'a [u8], signature: &[u8; 4]) -> Option<&'a [u8]> {
    if profile.len() < 132 || &profile[36..40] != b"acsp" {
        return None;
    }
    let declared_size = u32::from_be_bytes(profile[0..4].try_into().ok()?) as usize;
    if declared_size > profile.len() || declared_size < 132 {
        return None;
    }
    let count = u32::from_be_bytes(profile[128..132].try_into().ok()?) as usize;
    let table_end = 132usize.checked_add(count.checked_mul(12)?)?;
    if table_end > declared_size {
        return None;
    }
    for index in 0..count {
        let base = 132 + index * 12;
        if &profile[base..base + 4] != signature {
            continue;
        }
        let offset = u32::from_be_bytes(profile[base + 4..base + 8].try_into().ok()?) as usize;
        let size = u32::from_be_bytes(profile[base + 8..base + 12].try_into().ok()?) as usize;
        let end = offset.checked_add(size)?;
        if end > declared_size {
            return None;
        }
        return Some(&profile[offset..end]);
    }
    None
}

pub(crate) fn is_linear_rec2020(profile: &[u8]) -> bool {
    let matrix = colorants();
    let expected_colorants = [
        (*b"rXYZ", [matrix[0][0], matrix[1][0], matrix[2][0]]),
        (*b"gXYZ", [matrix[0][1], matrix[1][1], matrix[2][1]]),
        (*b"bXYZ", [matrix[0][2], matrix[1][2], matrix[2][2]]),
    ];
    expected_colorants
        .iter()
        .all(|(signature, xyz)| tag(profile, signature) == Some(xyz_tag(*xyz).as_slice()))
        && [*b"rTRC", *b"gTRC", *b"bTRC"]
            .iter()
            .all(|signature| tag(profile, signature) == Some(linear_curve_tag().as_slice()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_has_valid_header_and_linear_rec2020_tags() {
        let profile = linear_rec2020();
        let declared_size = u32::from_be_bytes(profile[0..4].try_into().unwrap()) as usize;
        assert_eq!(declared_size, profile.len());
        assert_eq!(&profile[36..40], b"acsp");
        assert_eq!(&profile[16..20], b"RGB ");
        assert!(is_linear_rec2020(&profile));
        for signature in [*b"rTRC", *b"gTRC", *b"bTRC"] {
            let curve = tag(&profile, &signature).unwrap();
            assert_eq!(&curve[0..4], b"curv");
            assert_eq!(u32::from_be_bytes(curve[8..12].try_into().unwrap()), 0);
        }
    }

    #[test]
    fn recognition_checks_colorants_and_transfer() {
        let mut profile = linear_rec2020();
        let red = tag(&profile, b"rXYZ").unwrap().as_ptr() as usize - profile.as_ptr() as usize;
        profile[red + 8] ^= 1;
        assert!(!is_linear_rec2020(&profile));

        let mut profile = linear_rec2020();
        let red = tag(&profile, b"rTRC").unwrap().as_ptr() as usize - profile.as_ptr() as usize;
        profile[red + 11] = 1;
        assert!(!is_linear_rec2020(&profile));
    }

    #[test]
    fn rejects_truncated_tag_tables() {
        let profile = linear_rec2020();
        assert!(!is_linear_rec2020(&profile[..100]));
        assert!(tag(&profile[..140], b"rXYZ").is_none());
    }
}
