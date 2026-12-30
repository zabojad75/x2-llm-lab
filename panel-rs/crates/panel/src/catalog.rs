//! Model catalog and filename handling ported from `panel.py`.

use crate::guard::ApiError;
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
};

pub const CTX_MIN: i64 = 512;
pub const CTX_MAX: i64 = 262_144;

/// One selectable model in `/api/status`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModelCatalogEntry {
    pub name: String,
    pub size: u64,
    pub expected: Option<u64>,
    pub default_ctx: u32,
    pub partial: bool,
}

/// panel.py `default_ctx`: first case-insensitive filename prefix wins.
pub fn default_ctx(model_file: &str) -> u32 {
    let name = model_file.to_lowercase();
    for (prefix, ctx) in [
        ("qwen_qwen3.6", 131_072),
        ("qwen4", 131_072),
        ("thinkingcap-qwen4", 131_072),
        ("nemochonk", 262_144),
        ("devstral", 32_768),
        ("bielik", 32_768),
    ] {
        if name.starts_with(prefix) {
            return ctx;
        }
    }
    16_384
}

/// Validate the same ASCII filename allowlist as `MODEL_RE`.
pub fn safe_model_name(name: &str) -> Result<String, ApiError> {
    let name = name.trim();
    let valid = name.len() <= 200
        && name.ends_with(".gguf")
        && name.len() > 5
        && name.as_bytes()[0].is_ascii_alphanumeric()
        && name[..name.len() - 5]
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'+' | b'-'));
    if !valid {
        return Err(ApiError::new(
            400,
            "bad model filename (letters, digits, . _ + - and .gguf only)",
        ));
    }
    Ok(name.to_owned())
}

/// Validate a context after FastAPI has parsed the query integer.
pub fn safe_ctx(ctx: i64) -> Result<i64, ApiError> {
    if !(CTX_MIN..=CTX_MAX).contains(&ctx) {
        return Err(ApiError::new(
            400,
            format!("ctx must be between {CTX_MIN} and {CTX_MAX}"),
        ));
    }
    Ok(ctx)
}

/// Validated path of an existing model, including the Python `.part` 409 case.
pub fn model_path(models_dir: &Path, name: &str) -> Result<PathBuf, ApiError> {
    let name = safe_model_name(name)?;
    let path = models_dir.join(&name);
    if path.is_file() {
        return Ok(path);
    }
    if models_dir.join(format!("{name}.part")).exists() {
        return Err(ApiError::new(409, format!("{name} is still downloading")));
    }
    Err(ApiError::new(404, format!("model not found: {name}")))
}

pub fn safe_alias(alias: &str, model_file: &str) -> Result<String, ApiError> {
    let alias = alias.trim();
    let alias = if alias.is_empty() {
        default_alias(model_file)
    } else {
        alias.to_owned()
    };
    let bytes = alias.as_bytes();
    let valid = bytes.len() <= 64
        && bytes.first().is_some_and(u8::is_ascii_alphanumeric)
        && bytes[1..]
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b':' | b'-'));
    if !valid {
        return Err(ApiError::new(
            400,
            "bad alias (letters, digits, . _ : - only, max 64)",
        ));
    }
    Ok(alias)
}

pub fn default_alias(model_file: &str) -> String {
    model_base(model_file)
}

/// Model file for an alias or filename (mirrors panel.py `_find_model_file`).
pub fn find_model_file(models_dir: &Path, alias_or_file: &str) -> Option<PathBuf> {
    let direct = models_dir.join(alias_or_file);
    if direct.is_file() {
        return Some(direct);
    }
    let mut matches: Vec<PathBuf> = fs::read_dir(models_dir)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| {
                        name.ends_with(".gguf")
                            && !is_aux_model_file(name)
                            && path
                                .file_stem()
                                .and_then(|stem| stem.to_str())
                                .is_some_and(|stem| stem.starts_with(alias_or_file))
                    })
        })
        .collect();
    matches.sort();
    matches.into_iter().next()
}

pub fn check_complete(models_dir: &Path, model_file: &str) -> Result<(), ApiError> {
    let missing: Vec<String> = shard_paths(models_dir, model_file)
        .into_iter()
        .filter(|path| !path.is_file())
        .filter_map(|path| path.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();
    if !missing.is_empty() {
        return Err(ApiError::new(
            409,
            format!("model shard missing: {}", missing.join(", ")),
        ));
    }
    let expected = load_expected(models_dir)
        .get(model_file)
        .copied()
        .unwrap_or(0);
    let size = model_total_size(models_dir, model_file).unwrap_or(0);
    if expected > 0 && size < expected {
        return Err(ApiError::new(
            409,
            format!(
                "model still downloading ({:.1}/{:.1} GB) — wait for it to finish",
                size as f64 / 1e9,
                expected as f64 / 1e9
            ),
        ));
    }
    Ok(())
}

pub fn save_expected(models_dir: &Path, name: &str, size: Option<u64>) -> std::io::Result<()> {
    let path = models_dir.join(".expected.json");
    let mut values = fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|value| value.as_object().cloned())
        .unwrap_or_default();
    if let Some(size) = size {
        values.insert(name.to_owned(), serde_json::json!(size));
    } else {
        values.remove(name);
    }
    let text = serde_json::to_string_pretty(&serde_json::Value::Object(values))
        .map_err(std::io::Error::other)?;
    fs::write(path, text + "\n")
}

pub fn model_related_files(models_dir: &Path, model_file: &str) -> Vec<PathBuf> {
    let mut files = shard_paths(models_dir, model_file);
    if let Some(sidecar) = mtp_sidecar(models_dir, model_file)
        && !files.contains(&sidecar)
    {
        files.push(sidecar);
    }
    files
}

pub fn gguf_magic(path: &Path) -> Option<[u8; 4]> {
    use std::io::Read;
    let mut file = fs::File::open(path).ok()?;
    let mut magic = [0u8; 4];
    file.read_exact(&mut magic).ok()?;
    Some(magic)
}

/// Path stem with an interrupted-download `.part` suffix normalized away.
fn norm_stem(name: &str) -> String {
    let stem = Path::new(name)
        .file_stem()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_else(|| name.to_owned());
    stem.strip_suffix(".gguf").unwrap_or(&stem).to_owned()
}

struct ShardMatch {
    base: String,
    first: String,
    total: u32,
}

/// Match `-NNNNN-of-NNNNN` at the end of a normalized stem.
fn shard_match(stem: &str) -> Option<ShardMatch> {
    const SUFFIX_LEN: usize = 15; // -00001-of-00003
    if stem.len() < SUFFIX_LEN {
        return None;
    }
    let start = stem.len() - SUFFIX_LEN;
    let suffix = &stem[start..];
    let bytes = suffix.as_bytes();
    if bytes[0] != b'-'
        || !bytes[1..6].iter().all(u8::is_ascii_digit)
        || &bytes[6..10] != b"-of-"
        || !bytes[10..15].iter().all(u8::is_ascii_digit)
    {
        return None;
    }
    Some(ShardMatch {
        base: stem[..start].to_owned(),
        first: suffix[1..6].to_owned(),
        total: suffix[10..15].parse().ok()?,
    })
}

/// All final `.gguf` paths for a split model, or the original path for a
/// non-split file (including a non-split `.part` name, as in Python).
pub fn shard_paths(models_dir: &Path, model_file: &str) -> Vec<PathBuf> {
    let stem = norm_stem(model_file);
    let Some(shard) = shard_match(&stem) else {
        return vec![models_dir.join(model_file)];
    };
    (1..=shard.total)
        .map(|index| {
            models_dir.join(format!(
                "{}-{index:05}-of-{:05}.gguf",
                shard.base, shard.total
            ))
        })
        .collect()
}

/// Sum existing final shards; in-progress `.part` files are deliberately not
/// included in the estimator's weight size.
pub fn model_total_size(models_dir: &Path, model_file: &str) -> io::Result<u64> {
    let mut total = 0u64;
    for path in shard_paths(models_dir, model_file) {
        if path.is_file() {
            total += path.metadata()?.len();
        }
    }
    Ok(total)
}

/// Hide MTP sidecars and split shards 2..N, including their `.part` forms.
pub fn is_aux_model_file(name: &str) -> bool {
    if name.to_lowercase().starts_with("mtp-") {
        return true;
    }
    shard_match(&norm_stem(name)).is_some_and(|shard| shard.first != "00001")
}

fn is_word_character(character: char) -> bool {
    character == '_' || character.is_alphanumeric()
}

/// Strip the quant suffix recognized by `_QUANT_SUFFIX`.
fn strip_quant_suffix(stem: &str) -> String {
    let Some(dash) = stem.rfind('-') else {
        return stem.to_owned();
    };
    let suffix = &stem[dash + 1..];
    let upper = suffix.to_ascii_uppercase();
    if matches!(upper.as_str(), "F16" | "BF16" | "F32") {
        return stem[..dash].to_owned();
    }

    let bytes = suffix.as_bytes();
    let mut index = 0;
    if bytes.len() >= 2 && matches!(bytes[0], b'I' | b'i') && matches!(bytes[1], b'Q' | b'q') {
        index = 1;
    }
    if index >= bytes.len() || !matches!(bytes[index], b'Q' | b'q') {
        return stem.to_owned();
    }
    index += 1;
    if index >= bytes.len() || !bytes[index].is_ascii_digit() {
        return stem.to_owned();
    }
    index += 1;
    if suffix[index..].chars().all(is_word_character) {
        stem[..dash].to_owned()
    } else {
        stem.to_owned()
    }
}

/// Filename base used for aliases and MTP sidecar lookup.
pub fn model_base(model_file: &str) -> String {
    let stem = norm_stem(model_file);
    let stem = shard_match(&stem).map_or(stem.clone(), |shard| shard.base);
    strip_quant_suffix(&stem)
}

/// Find the external MTP draft sidecar next to a model.
pub fn mtp_sidecar(models_dir: &Path, model_file: &str) -> Option<PathBuf> {
    let base = model_base(model_file);
    let prefix = format!("mtp-{base}-");
    let Ok(entries) = fs::read_dir(models_dir) else {
        return None;
    };
    let mut candidates = entries
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name.starts_with(&prefix) && name.ends_with(".gguf"))
        .map(|name| models_dir.join(name))
        .collect::<Vec<_>>();
    candidates.sort();
    for candidate in candidates {
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    let direct = models_dir.join(format!("mtp-{base}.gguf"));
    direct.is_file().then_some(direct)
}

fn load_expected(models_dir: &Path) -> BTreeMap<String, u64> {
    let mut expected = BTreeMap::from([("qwen3-coder-30b-Q4_0.gguf".to_owned(), 17_379_990_688)]);
    let Ok(text) = fs::read_to_string(models_dir.join(".expected.json")) else {
        return expected;
    };
    let Ok(value_object) = serde_json::from_str::<serde_json::Value>(&text) else {
        return expected;
    };
    if let Some(values) = value_object.as_object() {
        for (name, value) in values {
            if let Some(size) = value.as_u64() {
                expected.insert(name.clone(), size);
            }
        }
    }
    expected
}

fn matching_names(models_dir: &Path, suffix: &str) -> Vec<String> {
    let Ok(entries) = fs::read_dir(models_dir) else {
        return Vec::new();
    };
    let mut names = entries
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name.ends_with(suffix))
        .collect::<Vec<_>>();
    names.sort();
    names
}

/// Port of `download_state()`: finished files are listed first, then `.part`
/// files, with split shards collapsed to the first/final catalog name.
pub fn download_state(models_dir: &Path) -> Vec<ModelCatalogEntry> {
    let expected = load_expected(models_dir);
    let mut names = matching_names(models_dir, ".gguf");
    names.extend(matching_names(models_dir, ".gguf.part"));
    let mut seen = HashSet::new();
    let mut output = Vec::new();

    for name in names {
        let base = if name.ends_with(".part") {
            name[..name.len() - 5].to_owned()
        } else {
            name
        };
        if is_aux_model_file(&base) || seen.contains(&base) {
            continue;
        }
        seen.insert(base.clone());

        let mut size = 0u64;
        let mut partial = false;
        for path in shard_paths(models_dir, &base) {
            if path.is_file() {
                if let Ok(metadata) = path.metadata() {
                    size += metadata.len();
                }
            } else {
                partial = true;
                let part = path.with_file_name(format!(
                    "{}.part",
                    path.file_name().unwrap_or_default().to_string_lossy()
                ));
                if part.is_file()
                    && let Ok(metadata) = part.metadata()
                {
                    size += metadata.len();
                }
            }
        }
        let expected_size = expected.get(&base).copied();
        partial |= expected_size.is_some_and(|expected| expected != 0 && size < expected);
        output.push(ModelCatalogEntry {
            name: base.clone(),
            size,
            expected: expected_size,
            default_ctx: default_ctx(&base),
            partial,
        });
    }
    output
}
