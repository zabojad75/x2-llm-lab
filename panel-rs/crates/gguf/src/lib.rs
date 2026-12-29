//! Header-only GGUF parsing and quant-type reporting.
//!
//! This crate deliberately stops after the tensor information records. It never
//! seeks to or reads the tensor data section, which makes it suitable for large
//! models and for callers that only need metadata or a quant histogram.

use anyhow::{Context, Result, anyhow, bail};
use std::{
    collections::{BTreeMap, HashMap},
    fs::File,
    io::{BufReader, Read},
    path::Path,
    sync::LazyLock,
};

mod derived;
pub use derived::{DerivedMetadata, derive_metadata, read_derived_metadata};

/// Maximum number of example tensor names retained for each quant type.
pub const MAX_EXAMPLES: usize = 4;

/// Metadata keys printed by the reference `gguf_types.py` report, in order.
pub const SELECTED_METADATA_KEYS: [&str; 6] = [
    "general.architecture",
    "general.name",
    "llama.block_count",
    "llama.embedding_length",
    "llama.context_length",
    "tokenizer.ggml.model",
];

/// GGUF quant type IDs and their names, matching `scripts/gguf_types.py`.
///
/// IDs 4 and 5 are intentionally absent, just as they are in the Python map.
/// A [`LazyLock`] keeps this a real map without requiring another dependency.
pub static TYPES: LazyLock<BTreeMap<u32, &'static str>> = LazyLock::new(|| {
    BTreeMap::from([
        (0, "F32"),
        (1, "F16"),
        (2, "Q4_0"),
        (3, "Q4_1"),
        (6, "Q5_0"),
        (7, "Q5_1"),
        (8, "Q8_0"),
        (9, "Q8_1"),
        (10, "Q2_K"),
        (11, "Q3_K"),
        (12, "Q4_K"),
        (13, "Q5_K"),
        (14, "Q6_K"),
        (15, "Q8_K"),
        (16, "IQ2_XXS"),
        (17, "IQ2_XS"),
        (18, "IQ3_XXS"),
        (19, "IQ1_S"),
        (20, "IQ4_NL"),
        (21, "IQ3_S"),
        (22, "IQ2_S"),
        (23, "IQ4_XS"),
        (24, "I8"),
        (25, "I16"),
        (26, "I32"),
        (27, "I64"),
        (28, "F64"),
        (29, "IQ1_M"),
        (30, "BF16"),
        (31, "Q4_0_4_4"),
        (32, "Q4_0_4_8"),
        (33, "Q4_0_8_8"),
        (34, "Q4_0_8_4"),
        (35, "Q4_1_4_4"),
        (36, "Q4_1_4_8"),
        (37, "Q4_1_8_8"),
        (38, "Q4_1_8_4"),
        (39, "Q5_0_4_4"),
        (40, "Q5_0_4_8"),
        (41, "Q5_0_8_8"),
        (42, "Q5_0_8_4"),
        (43, "Q5_1_4_4"),
        (44, "Q5_1_4_8"),
        (45, "Q5_1_8_8"),
        (46, "Q5_1_8_4"),
        (47, "IQ2_XXS_4_4"),
        (48, "IQ2_XXS_4_8"),
        (49, "IQ2_XXS_8_8"),
        (50, "IQ2_XXS_8_4"),
        (51, "IQ2_XS_4_4"),
        (52, "IQ2_XS_4_8"),
        (53, "IQ2_XS_8_8"),
        (54, "IQ2_XS_8_4"),
        (55, "IQ3_XXS_4_4"),
        (56, "IQ3_XXS_4_8"),
        (57, "IQ3_XXS_8_8"),
        (58, "IQ3_XXS_8_4"),
        (59, "IQ1_S_4_4"),
        (60, "IQ1_S_4_8"),
        (61, "IQ1_S_8_8"),
        (62, "IQ1_S_8_4"),
        (63, "IQ4_NL_4_4"),
        (64, "IQ4_NL_4_8"),
        (65, "IQ4_NL_8_8"),
        (66, "IQ4_NL_8_4"),
        (67, "IQ3_S_4_4"),
        (68, "IQ3_S_4_8"),
        (69, "IQ3_S_8_8"),
        (70, "IQ3_S_8_4"),
        (71, "IQ2_S_4_4"),
        (72, "IQ2_S_4_8"),
        (73, "IQ2_S_8_8"),
        (74, "IQ2_S_8_4"),
        (75, "IQ4_XS_4_4"),
        (76, "IQ4_XS_4_8"),
        (77, "IQ4_XS_8_8"),
        (78, "IQ4_XS_8_4"),
        (79, "I8_4_4"),
        (80, "I8_4_8"),
        (81, "I8_8_8"),
        (82, "I8_8_4"),
        (83, "I16_4_4"),
        (84, "I16_4_8"),
        (85, "I16_8_8"),
        (86, "I16_8_4"),
        (87, "I32_4_4"),
        (88, "I32_4_8"),
        (89, "I32_8_8"),
        (90, "I32_8_4"),
        (91, "I64_4_4"),
        (92, "I64_4_8"),
        (93, "I64_8_8"),
        (94, "I64_8_4"),
        (95, "F64_4_4"),
        (96, "F64_4_8"),
        (97, "F64_8_8"),
        (98, "F64_8_4"),
        (99, "IQ1_M_4_4"),
        (100, "IQ1_M_4_8"),
        (101, "IQ1_M_8_8"),
        (102, "IQ1_M_8_4"),
        (103, "BF16_4_4"),
        (104, "BF16_4_8"),
        (105, "BF16_8_8"),
        (106, "BF16_8_4"),
        (107, "Q4_K_4_4"),
        (108, "Q4_K_4_8"),
        (109, "Q4_K_8_8"),
        (110, "Q4_K_8_4"),
        (111, "Q5_K_4_4"),
        (112, "Q5_K_4_8"),
        (113, "Q5_K_8_8"),
        (114, "Q5_K_8_4"),
        (115, "Q6_K_4_4"),
        (116, "Q6_K_4_8"),
        (117, "Q6_K_8_8"),
        (118, "Q6_K_8_4"),
        (119, "IQ2_K"),
        (120, "IQ2_K_4_4"),
        (121, "IQ2_K_4_8"),
        (122, "IQ2_K_8_8"),
        (123, "IQ2_K_8_4"),
        (124, "IQ3_K"),
        (125, "IQ3_K_4_4"),
        (126, "IQ3_K_4_8"),
        (127, "IQ3_K_8_8"),
        (128, "IQ3_K_8_4"),
        (129, "IQ4_K"),
        (130, "IQ4_K_4_4"),
        (131, "IQ4_K_4_8"),
        (132, "IQ4_K_8_8"),
        (133, "IQ4_K_8_4"),
        (134, "IQ5_K"),
        (135, "IQ5_K_4_4"),
        (136, "IQ5_K_4_8"),
        (137, "IQ5_K_8_8"),
        (138, "IQ5_K_8_4"),
        (139, "IQ6_K"),
        (140, "IQ6_K_4_4"),
        (141, "IQ6_K_4_8"),
        (142, "IQ6_K_8_8"),
        (143, "IQ6_K_8_4"),
        (144, "MQ4_0"),
        (145, "MQ4_1"),
        (146, "MQ5_0"),
        (147, "MQ5_1"),
        (148, "MQ8_0"),
        (149, "Q4_0_R8"),
        (150, "Q4_1_R8"),
        (151, "Q5_0_R8"),
        (152, "Q5_1_R8"),
        (153, "Q8_0_R8"),
        (154, "Q2_K_R8"),
        (155, "Q3_K_R8"),
        (156, "Q4_K_R8"),
        (157, "Q5_K_R8"),
        (158, "Q6_K_R8"),
        (159, "MXFP4"),
        (160, "MXFP4_R8"),
        (161, "Q8_K_R8"),
        (162, "IQ2_XXS_R8"),
        (163, "IQ2_XS_R8"),
    ])
});

/// Return the quant name for a type ID, or `None` for an unknown ID.
pub fn quant_type_name(type_id: u32) -> Option<&'static str> {
    TYPES.get(&type_id).copied()
}

/// Return a quant name, using the same unknown-type label as the Python script.
pub fn quant_type_label(type_id: u32) -> String {
    quant_type_name(type_id)
        .map(str::to_owned)
        .unwrap_or_else(|| format!("UNKNOWN({type_id})"))
}

/// A GGUF metadata value, retaining the actual signedness and float type.
///
/// Arrays contain values of `element_type`; string arrays therefore contain
/// `MetadataValue::String` entries, while fixed-size arrays contain their scalar
/// values rather than being discarded.
#[derive(Debug, Clone, PartialEq)]
pub enum MetadataValue {
    U8(u8),
    I8(i8),
    U16(u16),
    I16(i16),
    U32(u32),
    I32(i32),
    F32(f32),
    Bool(bool),
    String(String),
    Array {
        element_type: u32,
        values: Vec<MetadataValue>,
    },
    U64(u64),
    I64(i64),
    F64(f64),
}

impl MetadataValue {
    /// Format a value using the reference Python script's text conventions.
    ///
    /// The Python reference reads signed and floating scalar payloads as
    /// unsigned integers and represents non-string arrays as
    /// `<array N x type E>`. Keeping that behavior here makes the binary's
    /// output compatible with the script, while the enum above still exposes
    /// the correctly typed values to Rust callers.
    pub fn to_python_string(&self) -> String {
        match self {
            Self::I8(value) => (*value as u8).to_string(),
            Self::I16(value) => (*value as u16).to_string(),
            Self::I32(value) => (*value as u32).to_string(),
            Self::I64(value) => (*value as u64).to_string(),
            Self::F32(value) => (*value).to_bits().to_string(),
            Self::F64(value) => (*value).to_bits().to_string(),
            Self::Bool(value) => u8::from(*value).to_string(),
            Self::String(value) => value.clone(),
            Self::Array {
                element_type: 8,
                values,
            } => format!(
                "[{}]",
                values
                    .iter()
                    .map(|value| value.python_repr())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Self::Array {
                element_type,
                values,
            } => format!("<array {} x type {}>", values.len(), element_type),
            _ => self.python_repr(),
        }
    }

    /// Python-style representation used inside string arrays and nested values.
    fn python_repr(&self) -> String {
        match self {
            Self::U8(value) => value.to_string(),
            Self::I8(value) => value.to_string(),
            Self::U16(value) => value.to_string(),
            Self::I16(value) => value.to_string(),
            Self::U32(value) => value.to_string(),
            Self::I32(value) => value.to_string(),
            Self::F32(value) => python_float(*value as f64),
            Self::Bool(value) => if *value { "True" } else { "False" }.to_owned(),
            Self::String(value) => python_string_repr(value),
            Self::Array { values, .. } => format!(
                "[{}]",
                values
                    .iter()
                    .map(|value| value.python_repr())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Self::U64(value) => value.to_string(),
            Self::I64(value) => value.to_string(),
            Self::F64(value) => python_float(*value),
        }
    }
}

/// Information from one GGUF tensor information record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TensorInfo {
    pub name: String,
    pub ndims: u32,
    pub dims: Vec<u64>,
    pub type_id: u32,
    pub offset: u64,
}

/// Count and a bounded set of example names for one quant type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuantTypeCount {
    pub type_id: u32,
    pub name: String,
    pub count: u64,
    pub examples: Vec<String>,
}

/// The parsed GGUF header, metadata, and tensor information records.
#[derive(Debug, Clone, PartialEq)]
pub struct Gguf {
    pub version: u32,
    pub n_tensors: u64,
    pub n_kv: u64,
    /// All metadata when `want_meta` was true; otherwise empty.
    pub metadata: BTreeMap<String, MetadataValue>,
    pub tensors: Vec<TensorInfo>,
    /// Sorted by descending count, with first-seen order breaking ties.
    pub quant_histogram: Vec<QuantTypeCount>,
}

impl Gguf {
    /// Look up one metadata value without exposing the map's implementation.
    pub fn metadata_value(&self, key: &str) -> Option<&MetadataValue> {
        self.metadata.get(key)
    }
}

/// Read and parse a GGUF header from a file.
///
/// Set `want_meta` to false when only tensor information and quant counts are
/// needed. The metadata values are still consumed so the tensor records start
/// at the correct offset.
pub fn read_gguf(path: impl AsRef<Path>, want_meta: bool) -> Result<Gguf> {
    let path = path.as_ref();
    let file = File::open(path).with_context(|| format!("opening GGUF file {}", path.display()))?;
    parse_gguf(BufReader::new(file), want_meta)
        .with_context(|| format!("parsing GGUF file {}", path.display()))
}

/// Parse a GGUF header from any reader.
///
/// No bytes after the final tensor information record are consumed.
pub fn parse_gguf<R: Read>(reader: R, want_meta: bool) -> Result<Gguf> {
    let mut reader = GgufReader::new(reader);

    let magic = reader.read_array::<4>()?;
    if &magic != b"GGUF" {
        bail!("invalid GGUF magic: {magic:?}");
    }

    let version = reader.read_u32()?;
    // GGUF v1/v2 store both counts as u32; v3 widened them to u64.
    let n_tensors = if version >= 3 {
        reader.read_u64()?
    } else {
        u64::from(reader.read_u32()?)
    };
    let n_kv = if version >= 3 {
        reader.read_u64()?
    } else {
        u64::from(reader.read_u32()?)
    };

    let mut metadata = BTreeMap::new();
    for _ in 0..n_kv {
        let key = reader.read_string()?;
        let value_type = reader.read_u32()?;
        let value = reader
            .read_value(value_type)
            .with_context(|| format!("reading metadata key {key:?}"))?;
        if want_meta {
            metadata.insert(key, value);
        }
    }

    let tensor_count = usize::try_from(n_tensors)
        .context("GGUF tensor count does not fit in memory on this platform")?;
    let mut tensors = Vec::new();
    tensors
        .try_reserve_exact(tensor_count)
        .map_err(|_| anyhow!("GGUF tensor count is too large"))?;

    // A Vec preserves first-seen order for ties, as Counter.most_common() does.
    let mut histogram = Vec::<QuantTypeCount>::new();
    let mut histogram_indices = HashMap::<u32, usize>::new();

    for _ in 0..tensor_count {
        let name = reader.read_string()?;
        let ndims = reader.read_u32()?;
        let dim_count =
            usize::try_from(ndims).context("GGUF tensor dimension count does not fit in memory")?;
        let mut dims = Vec::new();
        dims.try_reserve_exact(dim_count)
            .map_err(|_| anyhow!("GGUF tensor dimension count is too large"))?;
        for _ in 0..dim_count {
            dims.push(reader.read_u64()?);
        }
        let type_id = reader.read_u32()?;
        let offset = reader.read_u64()?;

        let name_for_histogram = name.clone();
        let index = match histogram_indices.get(&type_id) {
            Some(index) => *index,
            None => {
                let index = histogram.len();
                histogram_indices.insert(type_id, index);
                histogram.push(QuantTypeCount {
                    type_id,
                    name: quant_type_label(type_id),
                    count: 0,
                    examples: Vec::new(),
                });
                index
            }
        };
        let entry = &mut histogram[index];
        entry.count += 1;
        if entry.examples.len() < MAX_EXAMPLES {
            entry.examples.push(name_for_histogram);
        }

        tensors.push(TensorInfo {
            name,
            ndims,
            dims,
            type_id,
            offset,
        });
    }

    // `sort_by_key` is stable, so equal counts retain first-seen order.
    histogram.sort_by_key(|entry| std::cmp::Reverse(entry.count));

    Ok(Gguf {
        version,
        n_tensors,
        n_kv,
        metadata,
        tensors,
        quant_histogram: histogram,
    })
}

/// Render the same report as `python3 scripts/gguf_types.py <path>`.
pub fn format_report(path: &Path, gguf: &Gguf) -> String {
    let mut output = String::new();
    output.push_str(&format!("== {}\n", path.display()));
    output.push_str(&format!(
        "   gguf v{}, {} tensors\n",
        gguf.version, gguf.n_tensors
    ));

    for key in SELECTED_METADATA_KEYS {
        if let Some(value) = gguf.metadata.get(key) {
            output.push_str(&format!("   {key} = {}\n", value.to_python_string()));
        }
    }

    for entry in &gguf.quant_histogram {
        // The reference retains four names in its API but prints only two.
        let examples = entry
            .examples
            .iter()
            .take(2)
            .map(|name| python_string_repr(name))
            .collect::<Vec<_>>()
            .join(", ");
        output.push_str(&format!(
            "   {:16} {:5}  e.g. [{}]\n",
            entry.name, entry.count, examples
        ));
    }
    output
}

/// A small little-endian reader with checked allocations for variable-length
/// strings and arrays.
struct GgufReader<R> {
    inner: BufReader<R>,
}

impl<R: Read> GgufReader<R> {
    fn new(reader: R) -> Self {
        Self {
            inner: BufReader::new(reader),
        }
    }

    fn read_array<const N: usize>(&mut self) -> Result<[u8; N]> {
        let mut bytes = [0; N];
        self.inner
            .read_exact(&mut bytes)
            .context("unexpected end of GGUF header")?;
        Ok(bytes)
    }

    fn read_u8(&mut self) -> Result<u8> {
        Ok(self.read_array::<1>()?[0])
    }

    fn read_u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.read_array()?))
    }

    fn read_u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.read_array()?))
    }

    fn read_u64(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(self.read_array()?))
    }

    fn read_string(&mut self) -> Result<String> {
        let length = self.read_u64()?;
        let length = usize::try_from(length).context("GGUF string is too large")?;
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(length)
            .map_err(|_| anyhow!("GGUF string is too large"))?;
        bytes.resize(length, 0);
        self.inner
            .read_exact(&mut bytes)
            .context("unexpected end of GGUF string")?;
        // The Python reference uses UTF-8 decoding with replacement.
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    fn read_value(&mut self, value_type: u32) -> Result<MetadataValue> {
        match value_type {
            0 => Ok(MetadataValue::U8(self.read_u8()?)),
            1 => Ok(MetadataValue::I8(self.read_u8()? as i8)),
            2 => Ok(MetadataValue::U16(self.read_u16()?)),
            3 => Ok(MetadataValue::I16(self.read_u16()? as i16)),
            4 => Ok(MetadataValue::U32(self.read_u32()?)),
            5 => Ok(MetadataValue::I32(self.read_u32()? as i32)),
            6 => Ok(MetadataValue::F32(f32::from_bits(self.read_u32()?))),
            7 => {
                let value = self.read_u8()?;
                if value > 1 {
                    bail!("invalid GGUF boolean value {value}");
                }
                Ok(MetadataValue::Bool(value == 1))
            }
            8 => Ok(MetadataValue::String(self.read_string()?)),
            9 => {
                let element_type = self.read_u32()?;
                if element_type > 12 {
                    bail!("unsupported GGUF array element type {element_type}");
                }
                let length = self.read_u64()?;
                let length = usize::try_from(length).context("GGUF metadata array is too large")?;
                let mut values = Vec::new();
                values
                    .try_reserve_exact(length)
                    .map_err(|_| anyhow!("GGUF metadata array is too large"))?;
                for _ in 0..length {
                    values.push(self.read_value(element_type)?);
                }
                Ok(MetadataValue::Array {
                    element_type,
                    values,
                })
            }
            10 => Ok(MetadataValue::U64(self.read_u64()?)),
            11 => Ok(MetadataValue::I64(self.read_u64()? as i64)),
            12 => Ok(MetadataValue::F64(f64::from_bits(self.read_u64()?))),
            _ => bail!("unsupported GGUF metadata value type {value_type}"),
        }
    }
}

/// Python's `repr` for the string cases relevant to tensor names and metadata.
fn python_string_repr(value: &str) -> String {
    let quote = if value.contains('\'') && !value.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut output = String::new();
    output.push(quote);
    for character in value.chars() {
        match character {
            '\\' => output.push_str("\\\\"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            character if character == quote => {
                output.push('\\');
                output.push(character);
            }
            character if character.is_control() => {
                let code = character as u32;
                if code <= 0xff {
                    output.push_str(&format!("\\x{code:02x}"));
                } else if code <= 0xffff {
                    output.push_str(&format!("\\u{code:04x}"));
                } else {
                    output.push_str(&format!("\\U{code:08x}"));
                }
            }
            character => output.push(character),
        }
    }
    output.push(quote);
    output
}

/// Format a float closely to Python's `str(float)`, including exponent signs
/// and two-digit exponents. Scalar floats normally use the reference script's
/// raw-integer compatibility path above; this also covers nested values.
fn python_float(value: f64) -> String {
    if value.is_nan() {
        return "nan".to_owned();
    }
    if value == f64::INFINITY {
        return "inf".to_owned();
    }
    if value == f64::NEG_INFINITY {
        return "-inf".to_owned();
    }

    let text = format!("{value:?}");
    if let Some((mantissa, exponent)) = text.split_once('e') {
        let exponent: i32 = exponent
            .parse()
            .expect("Rust float Debug output has a numeric exponent");
        return format!(
            "{mantissa}e{}{:02}",
            if exponent < 0 { '-' } else { '+' },
            exponent.abs()
        );
    }
    if text.contains('.') {
        text
    } else {
        format!("{text}.0")
    }
}

#[cfg(test)]
mod tests;
