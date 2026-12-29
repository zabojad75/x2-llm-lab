use super::*;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

static NEXT_TEMP_FILE: AtomicU64 = AtomicU64::new(0);

struct TempGGUF {
    path: PathBuf,
}

impl TempGGUF {
    fn write(bytes: &[u8]) -> Self {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let sequence = NEXT_TEMP_FILE.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "llmnpu-gguf-test-{}-{timestamp}-{sequence}.gguf",
            std::process::id()
        ));
        fs::write(&path, bytes).unwrap();
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempGGUF {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn push_u32(bytes: &mut Vec<u8>, value: u32) {
    bytes.extend_from_slice(&value.to_le_bytes());
}

fn push_u64(bytes: &mut Vec<u8>, value: u64) {
    bytes.extend_from_slice(&value.to_le_bytes());
}

fn push_string(bytes: &mut Vec<u8>, value: &str) {
    push_u64(bytes, value.len() as u64);
    bytes.extend_from_slice(value.as_bytes());
}

fn push_metadata_header(bytes: &mut Vec<u8>, key: &str, value_type: u32) {
    push_string(bytes, key);
    push_u32(bytes, value_type);
}

fn push_scalar_metadata(bytes: &mut Vec<u8>, key: &str, value_type: u32, value: &[u8]) {
    push_metadata_header(bytes, key, value_type);
    bytes.extend_from_slice(value);
}

fn push_array_header(bytes: &mut Vec<u8>, key: &str, element_type: u32, length: u64) {
    push_metadata_header(bytes, key, 9);
    push_u32(bytes, element_type);
    push_u64(bytes, length);
}

fn push_tensor(bytes: &mut Vec<u8>, name: &str, dims: &[u64], type_id: u32) {
    push_string(bytes, name);
    push_u32(bytes, dims.len() as u32);
    for dim in dims {
        push_u64(bytes, *dim);
    }
    push_u32(bytes, type_id);
    push_u64(bytes, 123_456);
}

/// Build a complete header with no tensor data after the tensor infos.
fn synthetic_gguf() -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"GGUF");
    push_u32(&mut bytes, 3); // version
    push_u64(&mut bytes, 10); // tensor count
    push_u64(&mut bytes, 18); // metadata count

    push_scalar_metadata(&mut bytes, "u8", 0, &[7]);
    push_scalar_metadata(&mut bytes, "i8", 1, &[(-2i8) as u8]);
    push_scalar_metadata(&mut bytes, "u16", 2, &65_000u16.to_le_bytes());
    push_scalar_metadata(&mut bytes, "i16", 3, &(-1_234i16).to_le_bytes());
    push_scalar_metadata(&mut bytes, "u32", 4, &4_000_000_000u32.to_le_bytes());
    push_scalar_metadata(&mut bytes, "i32", 5, &(-123_456i32).to_le_bytes());
    push_scalar_metadata(&mut bytes, "f32", 6, &1.5f32.to_bits().to_le_bytes());
    push_scalar_metadata(&mut bytes, "bool", 7, &[1]);
    push_metadata_header(&mut bytes, "string", 8);
    push_string(&mut bytes, "hello");

    push_array_header(&mut bytes, "string_array", 8, 2);
    push_string(&mut bytes, "one");
    push_string(&mut bytes, "two");

    push_array_header(&mut bytes, "u32_array", 4, 3);
    for value in [10u32, 20, 30] {
        push_u32(&mut bytes, value);
    }

    push_scalar_metadata(&mut bytes, "u64", 10, &9_000_000_000u64.to_le_bytes());
    push_scalar_metadata(&mut bytes, "i64", 11, &(-9_000_000_000i64).to_le_bytes());
    push_scalar_metadata(&mut bytes, "f64", 12, &(-2.25f64).to_bits().to_le_bytes());

    push_array_header(&mut bytes, "f64_array", 12, 2);
    for value in [1.0f64, 2.5] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    push_array_header(&mut bytes, "empty_array", 2, 0);

    push_metadata_header(&mut bytes, "general.name", 8);
    push_string(&mut bytes, "synthetic");
    push_scalar_metadata(&mut bytes, "llama.block_count", 4, &12u32.to_le_bytes());

    // Five Q8_0 tensors exercise the four-name example limit. The other
    // types also exercise first-seen tie ordering and an unknown type ID.
    push_tensor(&mut bytes, "tensor.0", &[2, 3], 8);
    push_tensor(&mut bytes, "tensor.1", &[4], 0);
    push_tensor(&mut bytes, "tensor.2", &[1, 2, 3], 8);
    push_tensor(&mut bytes, "tensor.3", &[], 2);
    push_tensor(&mut bytes, "tensor.4", &[8], 8);
    push_tensor(&mut bytes, "tensor.5", &[2], 0);
    push_tensor(&mut bytes, "tensor.6", &[1], 163);
    push_tensor(&mut bytes, "tensor.7", &[1], 8);
    push_tensor(&mut bytes, "tensor.8", &[1], 999);
    push_tensor(&mut bytes, "tensor.9", &[1], 8);
    bytes
}

#[test]
fn parses_all_metadata_types_and_tensor_infos() {
    let file = TempGGUF::write(&synthetic_gguf());
    let gguf = read_gguf(file.path(), true).unwrap();

    assert_eq!(gguf.version, 3);
    assert_eq!(gguf.n_tensors, 10);
    assert_eq!(gguf.n_kv, 18);
    assert_eq!(gguf.metadata.len(), 18);
    assert_eq!(gguf.metadata["u8"], MetadataValue::U8(7));
    assert_eq!(gguf.metadata["i8"], MetadataValue::I8(-2));
    assert_eq!(gguf.metadata["u16"], MetadataValue::U16(65_000));
    assert_eq!(gguf.metadata["i16"], MetadataValue::I16(-1_234));
    assert_eq!(gguf.metadata["u32"], MetadataValue::U32(4_000_000_000));
    assert_eq!(gguf.metadata["i32"], MetadataValue::I32(-123_456));
    assert_eq!(gguf.metadata["f32"], MetadataValue::F32(1.5));
    assert_eq!(gguf.metadata["bool"], MetadataValue::Bool(true));
    assert_eq!(
        gguf.metadata["string"],
        MetadataValue::String("hello".to_owned())
    );
    assert_eq!(
        gguf.metadata["string_array"],
        MetadataValue::Array {
            element_type: 8,
            values: vec![
                MetadataValue::String("one".to_owned()),
                MetadataValue::String("two".to_owned()),
            ],
        }
    );
    assert_eq!(
        gguf.metadata["u32_array"],
        MetadataValue::Array {
            element_type: 4,
            values: vec![
                MetadataValue::U32(10),
                MetadataValue::U32(20),
                MetadataValue::U32(30),
            ],
        }
    );
    assert_eq!(gguf.metadata["u64"], MetadataValue::U64(9_000_000_000));
    assert_eq!(gguf.metadata["i64"], MetadataValue::I64(-9_000_000_000));
    assert_eq!(gguf.metadata["f64"], MetadataValue::F64(-2.25));
    assert_eq!(
        gguf.metadata["f64_array"],
        MetadataValue::Array {
            element_type: 12,
            values: vec![MetadataValue::F64(1.0), MetadataValue::F64(2.5)],
        }
    );
    assert_eq!(
        gguf.metadata["empty_array"],
        MetadataValue::Array {
            element_type: 2,
            values: vec![],
        }
    );
    assert_eq!(gguf.metadata_value("missing"), None);

    assert_eq!(gguf.tensors.len(), 10);
    assert_eq!(gguf.tensors[0].name, "tensor.0");
    assert_eq!(gguf.tensors[0].ndims, 2);
    assert_eq!(gguf.tensors[0].dims, vec![2, 3]);
    assert_eq!(gguf.tensors[0].type_id, 8);
    assert_eq!(gguf.tensors[0].offset, 123_456);
    assert_eq!(gguf.tensors[3].ndims, 0);
    assert!(gguf.tensors[3].dims.is_empty());

    let histogram_names = gguf
        .quant_histogram
        .iter()
        .map(|entry| entry.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        histogram_names,
        vec!["Q8_0", "F32", "Q4_0", "IQ2_XS_R8", "UNKNOWN(999)"]
    );
    assert_eq!(gguf.quant_histogram[0].count, 5);
    let examples = gguf.quant_histogram[0]
        .examples
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>();
    assert_eq!(
        examples,
        vec!["tensor.0", "tensor.2", "tensor.4", "tensor.7"]
    );
    assert_eq!(gguf.quant_histogram[1].count, 2);
}

#[test]
fn optional_metadata_and_python_compatible_formatting() {
    let file = TempGGUF::write(&synthetic_gguf());
    let without_metadata = read_gguf(file.path(), false).unwrap();
    assert!(without_metadata.metadata.is_empty());
    assert_eq!(without_metadata.tensors.len(), 10);

    let gguf = read_gguf(file.path(), true).unwrap();
    assert_eq!(gguf.metadata["i8"].to_python_string(), "254");
    assert_eq!(
        gguf.metadata["string_array"].to_python_string(),
        "['one', 'two']"
    );
    assert_eq!(
        gguf.metadata["u32_array"].to_python_string(),
        "<array 3 x type 4>"
    );

    let report = format_report(Path::new("synthetic.gguf"), &gguf);
    assert!(report.starts_with("== synthetic.gguf\n   gguf v3, 10 tensors\n"));
    assert!(report.contains("   general.name = synthetic\n"));
    assert!(report.contains("   llama.block_count = 12\n"));
    assert!(report.contains("e.g. ['tensor.0', 'tensor.2']"));
    assert!(!report.contains("tensor.7"));
}

#[test]
fn exposes_the_complete_reference_quant_map() {
    assert_eq!(TYPES.len(), 162);
    assert_eq!(quant_type_name(0), Some("F32"));
    assert_eq!(quant_type_name(8), Some("Q8_0"));
    assert_eq!(quant_type_name(163), Some("IQ2_XS_R8"));
    assert_eq!(quant_type_name(4), None);
    assert_eq!(quant_type_label(4), "UNKNOWN(4)");
}

#[test]
fn rejects_invalid_magic() {
    assert!(parse_gguf(&b"NOPE"[..], true).is_err());
}

#[test]
fn derives_metrics_from_a_synthetic_gguf_header() {
    let mut bytes = b"GGUF".to_vec();
    push_u32(&mut bytes, 3);
    push_u64(&mut bytes, 0);
    push_u64(&mut bytes, 7);
    push_metadata_header(&mut bytes, "general.architecture", 8);
    push_string(&mut bytes, "test");
    push_scalar_metadata(&mut bytes, "test.block_count", 4, &4u32.to_le_bytes());
    push_array_header(&mut bytes, "test.attention.head_count_kv", 4, 4);
    for value in [1u32, 2, 3, 4] {
        push_u32(&mut bytes, value);
    }
    push_scalar_metadata(
        &mut bytes,
        "test.attention.key_length",
        4,
        &64u32.to_le_bytes(),
    );
    push_array_header(&mut bytes, "test.attention.recurrent_layers", 4, 4);
    for value in [0u32, 1, 0, 1] {
        push_u32(&mut bytes, value);
    }
    push_scalar_metadata(
        &mut bytes,
        "test.nextn_predict_layers",
        4,
        &1u32.to_le_bytes(),
    );
    push_scalar_metadata(&mut bytes, "test.expert_count", 4, &8u32.to_le_bytes());

    let file = TempGGUF::write(&bytes);
    let derived = read_derived_metadata(file.path()).unwrap();
    assert_eq!(derived.kv_bytes_per_token_fp16, Some(1024));
    assert_eq!(derived.mtp_layers, 1);
    assert!(derived.is_moe);
}

#[test]
fn parses_v2_counts_for_derived_metadata() {
    let mut bytes = b"GGUF".to_vec();
    push_u32(&mut bytes, 2);
    push_u32(&mut bytes, 0);
    push_u32(&mut bytes, 0);
    let file = TempGGUF::write(&bytes);
    let gguf = read_gguf(file.path(), true).unwrap();
    assert_eq!(gguf.version, 2);
    assert_eq!(gguf.n_tensors, 0);
    assert_eq!(gguf.n_kv, 0);
}
