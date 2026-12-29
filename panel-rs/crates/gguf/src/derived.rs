//! Derived model capabilities used by the panel's RAM estimator.
//!
//! The Python panel reads the header a second time for these values. Keeping
//! the derivation here lets Rust callers reuse the already parsed metadata while
//! preserving the same architecture-specific rules.

use crate::{Gguf, MetadataValue, read_gguf};
use anyhow::Result;
use std::path::Path;

/// Capabilities derived from a GGUF header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DerivedMetadata {
    /// FP16 K+V cache bytes per token, or `None` when the header does not
    /// contain enough architecture information to calculate it.
    pub kv_bytes_per_token_fp16: Option<i64>,
    /// Largest integer `<arch>.nextn_predict_layers` value, or zero.
    pub mtp_layers: i64,
    /// Whether any `<arch>.expert_count` metadata value is a positive integer.
    pub is_moe: bool,
}

impl DerivedMetadata {
    /// Whether the GGUF declares built-in multi-token prediction layers.
    pub fn has_mtp(&self) -> bool {
        self.mtp_layers > 0
    }
}

impl Gguf {
    /// Derive the panel's KV-cache, MoE, and MTP metadata from this header.
    pub fn derived_metadata(&self) -> DerivedMetadata {
        derive_metadata(self)
    }
}

/// Read a GGUF header and derive its panel metadata.
pub fn read_derived_metadata(path: impl AsRef<Path>) -> Result<DerivedMetadata> {
    Ok(read_gguf(path, true)?.derived_metadata())
}

/// Derive panel metadata from an already parsed GGUF header.
pub fn derive_metadata(gguf: &Gguf) -> DerivedMetadata {
    let mut mtp_layers = 0;
    let mut have_mtp_value = false;
    let mut is_moe = false;
    for (key, value) in &gguf.metadata {
        if key.ends_with(".nextn_predict_layers")
            && let Some(value) = integer(value)
        {
            // max(..., default=0) returns a negative value when the only
            // supplied values are negative, hence the explicit `seen` flag.
            if !have_mtp_value || value > mtp_layers {
                mtp_layers = value;
                have_mtp_value = true;
            }
        }
        if key.ends_with(".expert_count") && integer(value).is_some_and(|v| v > 0) {
            is_moe = true;
        }
    }

    DerivedMetadata {
        kv_bytes_per_token_fp16: calculate_kv_bytes_per_token(gguf, mtp_layers),
        mtp_layers,
        is_moe,
    }
}

/// GGUF integer metadata includes the signed and unsigned scalar types. The
/// Python reference also treats its boolean byte as an integer.
fn integer(value: &MetadataValue) -> Option<i64> {
    match value {
        MetadataValue::U8(value) => Some(i64::from(*value)),
        MetadataValue::I8(value) => Some(i64::from(*value)),
        MetadataValue::U16(value) => Some(i64::from(*value)),
        MetadataValue::I16(value) => Some(i64::from(*value)),
        MetadataValue::U32(value) => Some(i64::from(*value)),
        MetadataValue::I32(value) => Some(i64::from(*value)),
        MetadataValue::U64(value) => i64::try_from(*value).ok(),
        MetadataValue::I64(value) => Some(*value),
        MetadataValue::Bool(value) => Some(i64::from(*value)),
        _ => None,
    }
}

/// The reference parser returns `None` for string arrays and empty numeric
/// arrays. Those values therefore behave like missing metadata here, even
/// though the general parser retains them for other callers.
fn is_python_none(value: Option<&MetadataValue>) -> bool {
    match value {
        None => true,
        Some(MetadataValue::Array {
            element_type: 8, ..
        }) => true,
        Some(MetadataValue::Array { values, .. }) => values.is_empty(),
        _ => false,
    }
}

/// Return the list representation produced by the reference parser.
fn python_list(value: Option<&MetadataValue>) -> Option<&[MetadataValue]> {
    match value {
        Some(MetadataValue::Array {
            element_type: 8, ..
        }) => None,
        Some(MetadataValue::Array { values, .. }) if !values.is_empty() => Some(values),
        _ => None,
    }
}

fn python_truthy(value: Option<&MetadataValue>) -> bool {
    match value {
        None => false,
        Some(MetadataValue::U8(value)) => *value != 0,
        Some(MetadataValue::I8(value)) => *value != 0,
        Some(MetadataValue::U16(value)) => *value != 0,
        Some(MetadataValue::I16(value)) => *value != 0,
        Some(MetadataValue::U32(value)) => *value != 0,
        Some(MetadataValue::I32(value)) => *value != 0,
        Some(MetadataValue::F32(value)) => *value != 0.0,
        Some(MetadataValue::Bool(value)) => *value,
        Some(MetadataValue::String(value)) => !value.is_empty(),
        Some(MetadataValue::Array {
            element_type: 8, ..
        }) => false,
        Some(MetadataValue::Array { values, .. }) => !values.is_empty(),
        Some(MetadataValue::U64(value)) => *value != 0,
        Some(MetadataValue::I64(value)) => *value != 0,
        Some(MetadataValue::F64(value)) => *value != 0.0,
    }
}

/// Python's `value or 0`, followed by the integer operations used by the
/// reference. Invalid truthy types make the KV calculation unavailable.
fn integer_or_zero(value: Option<&MetadataValue>) -> Option<i64> {
    if !python_truthy(value) {
        Some(0)
    } else {
        value.and_then(integer)
    }
}

fn sum_integers<'a>(values: impl IntoIterator<Item = &'a MetadataValue>) -> Option<i64> {
    values
        .into_iter()
        .try_fold(0i64, |sum, value| sum.checked_add(integer(value)?))
}

fn floor_div(numerator: i64, denominator: i64) -> Option<i64> {
    if denominator == 0 {
        return None;
    }
    let quotient = numerator.checked_div(denominator)?;
    let remainder = numerator % denominator;
    if remainder != 0 && (remainder < 0) != (denominator < 0) {
        quotient.checked_sub(1)
    } else {
        Some(quotient)
    }
}

fn calculate_kv_bytes_per_token(gguf: &Gguf, mtp_layers: i64) -> Option<i64> {
    let architecture_value = gguf.metadata.get("general.architecture");
    let architecture = if !python_truthy(architecture_value) {
        String::new()
    } else {
        match architecture_value {
            Some(MetadataValue::String(value)) => value.to_lowercase(),
            _ => return None,
        }
    };
    let prefix = |suffix: &str| format!("{architecture}.{suffix}");

    let layers = integer_or_zero(gguf.metadata.get(&prefix("block_count")))?;
    let trunk = layers.checked_sub(mtp_layers)?;

    let head_count_key = prefix("attention.head_count");
    let head_count_kv_key = prefix("attention.head_count_kv");
    let head_count_kv_value = gguf.metadata.get(&head_count_kv_key);
    let head_count_kv_list = python_list(head_count_kv_value);
    let heads = if is_python_none(head_count_kv_value) {
        // Missing head_count_kv means MHA: use attention.head_count.
        integer_or_zero(gguf.metadata.get(&head_count_key))?
    } else if let Some(values) = head_count_kv_list {
        if values.len() as i64 == layers {
            sum_integers(values)?
        } else {
            integer_or_zero(values.first())?
        }
    } else {
        integer_or_zero(head_count_kv_value)?
    };

    let key_length_key = prefix("attention.key_length");
    let key_length_value = gguf.metadata.get(&key_length_key);
    let key_length = if is_python_none(key_length_value) {
        if heads != 0 {
            let embedding = integer_or_zero(gguf.metadata.get(&prefix("embedding_length")))?;
            let head_count = integer_or_zero(gguf.metadata.get(&head_count_key))?;
            if head_count != 0 {
                floor_div(embedding, head_count)?
            } else {
                0
            }
        } else {
            0
        }
    } else if let Some(values) = python_list(key_length_value) {
        integer_or_zero(values.first())?
    } else {
        integer_or_zero(key_length_value)?
    };

    let recurrent_key = prefix("attention.recurrent_layers");
    let recurrent_value = gguf.metadata.get(&recurrent_key);
    let recurrent_list = python_list(recurrent_value);
    let interval_value = gguf.metadata.get(&prefix("full_attention_interval"));
    let mut full_attention: Option<Vec<usize>> = None;

    if let Some(recurrent) = recurrent_list.filter(|values| values.len() as i64 == layers) {
        if trunk > 0 {
            // The Python list indexing raises when a negative MTP count makes
            // trunk longer than the metadata array; that makes KV unknown.
            if trunk > recurrent.len() as i64 {
                return None;
            }
            let mut indices = Vec::new();
            for index in 0..trunk {
                let index = usize::try_from(index).ok()?;
                if !python_truthy(recurrent.get(index)) {
                    indices.push(index);
                }
            }
            // The reference only installs a mask when at least one layer is
            // recurrent; an all-full list falls through to the dense formula.
            if !indices.is_empty() && (indices.len() as i64) < trunk {
                full_attention = Some(indices);
            }
        }
    } else if python_truthy(interval_value) && trunk > 0 {
        let interval = integer(interval_value?)?;
        let mut indices = Vec::new();
        for index in 0..trunk {
            let position = i128::from(index) + 1;
            if position % i128::from(interval) == 0 {
                indices.push(usize::try_from(index).ok()?);
            }
        }
        if !indices.is_empty() && (indices.len() as i64) < trunk {
            full_attention = Some(indices);
        }
    }

    if layers == 0 || heads == 0 || key_length == 0 {
        return None;
    }

    if let Some(indices) = full_attention {
        if let Some(values) = head_count_kv_list.filter(|values| values.len() as i64 == layers) {
            let mut selected_heads = 0i64;
            for index in indices {
                let value = values.get(index)?;
                selected_heads = selected_heads.checked_add(integer(value)?)?;
            }
            return key_length.checked_mul(selected_heads)?.checked_mul(4);
        }
        let full_count = i64::try_from(indices.len()).ok()?;
        return full_count
            .checked_mul(key_length)?
            .checked_mul(heads)?
            .checked_mul(4);
    }

    if let Some(values) = head_count_kv_list.filter(|values| values.len() as i64 == layers) {
        let total_heads = sum_integers(values)?;
        return key_length.checked_mul(total_heads)?.checked_mul(4);
    }

    layers
        .checked_mul(key_length)?
        .checked_mul(heads)?
        .checked_mul(4)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn header(entries: &[(&str, MetadataValue)]) -> Gguf {
        Gguf {
            version: 3,
            n_tensors: 0,
            n_kv: entries.len() as u64,
            metadata: entries
                .iter()
                .map(|(key, value)| ((*key).to_owned(), value.clone()))
                .collect::<BTreeMap<_, _>>(),
            tensors: Vec::new(),
            quant_histogram: Vec::new(),
        }
    }

    fn array(values: Vec<MetadataValue>) -> MetadataValue {
        MetadataValue::Array {
            element_type: 4,
            values,
        }
    }

    fn u32(value: u32) -> MetadataValue {
        MetadataValue::U32(value)
    }

    #[test]
    fn derives_dense_kv_moe_and_mtp() {
        let gguf = header(&[
            (
                "general.architecture",
                MetadataValue::String("llama".into()),
            ),
            ("llama.block_count", u32(4)),
            ("llama.attention.head_count", u32(8)),
            ("llama.embedding_length", u32(4096)),
            ("llama.expert_count", u32(8)),
            ("llama.nextn_predict_layers", u32(2)),
        ]);
        let derived = gguf.derived_metadata();
        assert_eq!(derived.kv_bytes_per_token_fp16, Some(65_536));
        assert!(derived.is_moe);
        assert_eq!(derived.mtp_layers, 2);
        assert!(derived.has_mtp());
    }

    #[test]
    fn hybrid_recurrent_mask_excludes_tail_and_uses_selected_heads() {
        let gguf = header(&[
            ("general.architecture", MetadataValue::String("test".into())),
            ("test.block_count", u32(4)),
            (
                "test.attention.head_count_kv",
                array(vec![u32(1), u32(2), u32(3), u32(4)]),
            ),
            ("test.attention.key_length", u32(64)),
            (
                "test.attention.recurrent_layers",
                array(vec![u32(0), u32(1), u32(0), u32(1)]),
            ),
            ("test.nextn_predict_layers", u32(1)),
        ]);
        let derived = gguf.derived_metadata();
        // Trunk layers 0 and 2 are full attention; their KV heads are 1 and 3.
        assert_eq!(derived.kv_bytes_per_token_fp16, Some(1024));
        assert_eq!(derived.mtp_layers, 1);
    }

    #[test]
    fn hybrid_interval_and_per_layer_key_length_follow_reference() {
        let gguf = header(&[
            ("general.architecture", MetadataValue::String("test".into())),
            ("test.block_count", u32(6)),
            ("test.attention.head_count_kv", u32(2)),
            ("test.attention.key_length", array(vec![u32(128), u32(256)])),
            ("test.full_attention_interval", u32(2)),
            ("test.nextn_predict_layers", u32(1)),
        ]);
        let derived = gguf.derived_metadata();
        // Five trunk layers, full layers 1 and 3, first key length 128.
        assert_eq!(derived.kv_bytes_per_token_fp16, Some(2048));
    }

    #[test]
    fn empty_arrays_are_missing_like_the_python_parser() {
        let gguf = header(&[
            (
                "general.architecture",
                MetadataValue::String("llama".into()),
            ),
            ("llama.block_count", u32(2)),
            ("llama.attention.head_count", u32(4)),
            ("llama.embedding_length", u32(1024)),
            ("llama.attention.head_count_kv", array(Vec::new())),
        ]);
        assert_eq!(gguf.derived_metadata().kv_bytes_per_token_fp16, Some(8192));
    }

    #[test]
    fn missing_architecture_leaves_other_capabilities_available() {
        let gguf = header(&[
            ("test.expert_count", u32(2)),
            ("test.nextn_predict_layers", u32(3)),
        ]);
        let derived = gguf.derived_metadata();
        assert_eq!(derived.kv_bytes_per_token_fp16, None);
        assert!(derived.is_moe);
        assert_eq!(derived.mtp_layers, 3);
    }
}
