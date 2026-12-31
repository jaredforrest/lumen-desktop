use super::{MetadataExt, Path, Unavailable, Value, fs};
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Facts(pub [i128; 6]);

impl Facts {
    pub fn read(path: &Path) -> Result<Self, Unavailable> {
        let info = fs::symlink_metadata(path).map_err(|error| match error.kind() {
            std::io::ErrorKind::PermissionDenied => Unavailable::new(
                "permission_denied",
                "Permission to inspect the selected file was denied",
            ),
            _ => Unavailable::new("source_changed", "The selected file is no longer available"),
        })?;
        Ok(Self::from_metadata(&info))
    }

    pub fn from_metadata(info: &fs::Metadata) -> Self {
        Self([
            i128::from(info.dev()),
            i128::from(info.ino()),
            i128::from(info.mode()),
            i128::from(info.size()),
            i128::from(info.mtime()) * 1_000_000_000 + i128::from(info.mtime_nsec()),
            i128::from(info.ctime()) * 1_000_000_000 + i128::from(info.ctime_nsec()),
        ])
    }

    pub fn wire(self) -> Vec<String> {
        self.0
            .into_iter()
            .map(|number| number.to_string())
            .collect()
    }

    pub fn parse(value: &Value) -> Result<Self, Unavailable> {
        let invalid = || Unavailable::new("invalid_request", "Invalid captured file version");
        let words = value
            .as_array()
            .filter(|words| words.len() == 6)
            .ok_or_else(invalid)?;
        let mut result = [0_i128; 6];
        for (index, word) in words.iter().enumerate() {
            let word = word.as_str().ok_or_else(invalid)?;
            let digits = word.strip_prefix('-').unwrap_or(word);
            if digits.is_empty()
                || digits.len() > 20
                || !digits.bytes().all(|byte| byte.is_ascii_digit())
                || (digits.len() > 1 && digits.starts_with('0'))
                || word == "-0"
            {
                return Err(invalid());
            }
            let number = word.parse::<i128>().map_err(|_| invalid())?;
            if number < -(1_i128 << 63) || number >= (1_i128 << 64) {
                return Err(invalid());
            }
            result[index] = number;
        }
        Ok(Self(result))
    }

    pub(super) fn supports_actions(self) -> bool {
        let mode = self.0[2] as u32;
        let kind = mode & 0o170000;
        kind == 0o100000 || kind == 0o040000
    }
}
