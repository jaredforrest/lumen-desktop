//! ImageMagick histograms contain count, RGB tuple, and optional alpha and labels.
use super::Result;

pub(super) fn visit(
    histogram: &str,
    mut sample: impl FnMut(&str, [i32; 3]) -> Result<()>,
) -> Result<()> {
    for line in histogram.lines() {
        let Some((count, rest)) = line.trim().split_once(':') else {
            continue;
        };
        let Some((_, tuple)) = rest.split_once('(') else {
            continue;
        };
        let Some((tuple, _)) = tuple.split_once(')') else {
            continue;
        };
        let channels = tuple
            .split(',')
            .take(3)
            .map(|part| part.trim().parse::<i32>())
            .collect::<std::result::Result<Vec<_>, _>>()?;
        if let Ok(rgb) = channels.try_into() {
            sample(count.trim(), rgb)?;
        }
    }
    Ok(())
}

pub(super) fn ink(histogram: &str, rgb: [u8; 3], tolerance: i32) -> Result<usize> {
    let mut pixels = 0;
    visit(histogram, |count, channels| {
        if channels
            .into_iter()
            .zip(rgb)
            .all(|(actual, target)| (actual - i32::from(target)).abs() <= tolerance)
        {
            pixels += count.parse::<usize>()?;
        }
        Ok(())
    })?;
    Ok(pixels)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn matches_each_fixture_threshold_and_ignores_alpha() -> Result<()> {
        let image =
            "header\n 1: (2,2,2,255)\n 2: (0,0,29)\n 4: (30,1,1)\n 8: (1,32,1)\n16: (33,2,2)";
        assert_eq!(ink(image, [0; 3], 2)?, 1);
        assert_eq!(ink(image, [0; 3], 29)?, 3);
        assert_eq!(ink(image, [0; 3], 32)?, 15);
        Ok(())
    }

    #[test]
    fn errors_on_invalid_channel_or_matching_count() {
        assert!(ink("1: (red,0,0)", [0; 3], 2).is_err());
        assert!(ink("?: (1,2,1)", [0; 3], 2).is_err());
        assert!(ink("?: (1,3,1)", [0; 3], 2).is_ok());
    }
}
