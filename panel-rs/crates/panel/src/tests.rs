use crate::{
    catalog::{
        CTX_MAX, CTX_MIN, check_complete, default_alias, default_ctx, download_state,
        find_model_file, gguf_magic, is_aux_model_file, model_base, model_path,
        model_related_files, model_total_size, mtp_sidecar, safe_alias, safe_ctx, safe_model_name,
        save_expected, shard_paths,
    },
    config::Config,
    estimate::{cpu_kv_bytes_factor, estimate, kv_bytes_factor},
    jobs::{JobCompletion, JobRegistry},
    process,
};
use llmnpu_gguf::MetadataValue;
use std::{collections::HashSet, sync::Arc};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_TEMP_DIR: AtomicU64 = AtomicU64::new(0);

struct TempRoot {
    path: PathBuf,
}

impl TempRoot {
    fn new() -> Self {
        let sequence = NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "llmnpu-panel-test-{}-{sequence}",
            std::process::id()
        ));
        fs::create_dir_all(path.join("models")).unwrap();
        Self { path }
    }

    fn models(&self) -> PathBuf {
        self.path.join("models")
    }

    fn config(&self) -> Config {
        Config {
            root: self.path.clone(),
            win_root: self.path.clone(),
            port: 8191,
            webui_port: 3000,
            gpu_port: 8081,
            cpu_port: 8082,
            npu_port: 18181,
            decide_port: 18182,
            allowed_hosts: HashSet::new(),
        }
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn write_sized(path: &Path, size: u64) {
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(path)
        .unwrap();
    file.set_len(size).unwrap();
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

fn push_test_metadata(bytes: &mut Vec<u8>, key: &str, value: &MetadataValue) {
    push_string(bytes, key);
    match value {
        MetadataValue::String(value) => {
            push_u32(bytes, 8);
            push_string(bytes, value);
        }
        MetadataValue::U32(value) => {
            push_u32(bytes, 4);
            push_u32(bytes, *value);
        }
        MetadataValue::Array {
            element_type,
            values,
        } => {
            push_u32(bytes, 9);
            push_u32(bytes, *element_type);
            push_u64(bytes, values.len() as u64);
            for value in values {
                let MetadataValue::U32(value) = value else {
                    panic!("test arrays contain u32 values");
                };
                push_u32(bytes, *value);
            }
        }
        _ => panic!("unsupported test metadata"),
    }
}

fn write_gguf(path: &Path, metadata: &[(&str, MetadataValue)], size: u64) {
    let mut bytes = b"GGUF".to_vec();
    push_u32(&mut bytes, 3);
    push_u64(&mut bytes, 0);
    push_u64(&mut bytes, metadata.len() as u64);
    for (key, value) in metadata {
        push_test_metadata(&mut bytes, key, value);
    }
    fs::write(path, bytes).unwrap();
    if size > fs::metadata(path).unwrap().len() {
        let file = fs::OpenOptions::new().write(true).open(path).unwrap();
        file.set_len(size).unwrap();
    }
}

fn dense_metadata(moe: bool) -> Vec<(&'static str, MetadataValue)> {
    let mut metadata = vec![
        (
            "general.architecture",
            MetadataValue::String("llama".to_owned()),
        ),
        ("llama.block_count", MetadataValue::U32(2)),
        ("llama.attention.head_count", MetadataValue::U32(2)),
        ("llama.embedding_length", MetadataValue::U32(1024)),
    ];
    if moe {
        metadata.push(("llama.expert_count", MetadataValue::U32(8)));
    }
    metadata
}

#[test]
fn catalog_collapses_shards_and_counts_part_bytes() {
    let root = TempRoot::new();
    let models = root.models();
    write_sized(&models.join("a.gguf"), 7);
    write_sized(&models.join("z.gguf"), 5);
    write_sized(&models.join("p.gguf.part"), 11);
    write_sized(&models.join("split-Q4_0-00001-of-00003.gguf"), 10);
    write_sized(&models.join("split-Q4_0-00002-of-00003.gguf"), 20);
    write_sized(&models.join("split-Q4_0-00003-of-00003.gguf.part"), 30);
    write_sized(&models.join("mtp-split-Q4_0.gguf"), 99);
    fs::write(
        models.join(".expected.json"),
        r#"{"a.gguf":7,"split-Q4_0-00001-of-00003.gguf":100,"z.gguf":10}"#,
    )
    .unwrap();

    let entries = download_state(&models);
    let names = entries
        .iter()
        .map(|entry| entry.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        names,
        vec![
            "a.gguf",
            "split-Q4_0-00001-of-00003.gguf",
            "z.gguf",
            "p.gguf",
        ]
    );
    let split = entries
        .iter()
        .find(|entry| entry.name.starts_with("split-"))
        .unwrap();
    assert_eq!(split.size, 60);
    assert_eq!(split.expected, Some(100));
    assert!(split.partial);
    assert_eq!(model_total_size(&models, &split.name).unwrap(), 30);
    assert_eq!(entries[0].expected, Some(7));
    assert!(!entries[0].partial);
    assert!(entries[2].partial); // expected size is larger than the file
    assert_eq!(entries[3].size, 11);
    assert!(entries[3].partial);
    assert!(is_aux_model_file("split-Q4_0-00002-of-00003.gguf.part"));
    assert!(is_aux_model_file("mtp-split-Q4_0.gguf"));
    assert_eq!(shard_paths(&models, &split.name).len(), 3);
}

#[test]
fn catalog_defaults_sidecars_and_validation_match_python() {
    let root = TempRoot::new();
    let models = root.models();
    write_sized(&models.join("NemoChonk-test-Q4_0.gguf"), 1);
    write_sized(&models.join("Qwen4-test-Q4_K_M-00001-of-00002.gguf"), 1);
    write_sized(&models.join("mtp-Qwen4-test-Q4_0.gguf"), 1);
    assert_eq!(default_ctx("NemoChonk-test-Q4_0.gguf"), 262_144);
    assert_eq!(default_ctx("Qwen4-test-Q4_K_M.gguf"), 131_072);
    assert_eq!(
        default_ctx("ThinkingCap-Qwen4-35B-A3B-Q4_K_M-00001-of-00002.gguf"),
        131_072
    );
    assert_eq!(default_ctx("other.gguf"), 16_384);
    assert_eq!(
        model_base("Qwen4-test-Q4_K_M-00001-of-00002.gguf"),
        "Qwen4-test"
    );
    assert_eq!(
        mtp_sidecar(&models, "Qwen4-test-Q4_K_M-00001-of-00002.gguf")
            .unwrap()
            .file_name()
            .unwrap(),
        "mtp-Qwen4-test-Q4_0.gguf"
    );
    assert!(safe_model_name("../secret.gguf").is_err());
    assert!(safe_model_name("missing.GGUF").is_err());
    assert!(safe_ctx(CTX_MIN).is_ok());
    assert!(safe_ctx(CTX_MAX).is_ok());
    assert!(safe_ctx(CTX_MIN - 1).is_err());
    assert!(safe_ctx(CTX_MAX + 1).is_err());

    let missing = model_path(&models, "missing.gguf").unwrap_err();
    assert_eq!(missing.status, 404);
    assert_eq!(missing.detail, "model not found: missing.gguf");
    write_sized(&models.join("downloading.gguf.part"), 1);
    let downloading = model_path(&models, "downloading.gguf").unwrap_err();
    assert_eq!(downloading.status, 409);
    assert_eq!(downloading.detail, "downloading.gguf is still downloading");
}

#[test]
fn estimate_uses_derived_kv_and_cpu_lane_factors() {
    let root = TempRoot::new();
    let models = root.models();
    let name = "dense-Q4_0.gguf";
    write_gguf(&models.join(name), &dense_metadata(false), 1_000_000_000);
    let value = estimate(&models, name, 262_144);
    assert_eq!(value["model"], name);
    assert_eq!(value["ctx"], 262_144);
    assert_eq!(value["need_gb"].as_f64(), Some(5.6));
    assert_eq!(value["weights_gb"].as_f64(), Some(1.0));
    assert_eq!(value["overhead_gb"].as_f64(), Some(2.5));
    assert_eq!(value["kv_gb_per_tok_fp16"].as_f64(), Some(8.192e-6));
    assert_eq!(value["kv_gb_per_tok"].as_f64(), Some(8.192e-6));
    assert_eq!(value["kv_cpu_gb_per_tok"].as_f64(), Some(4.352e-6));
    assert_eq!(value["weights_pinned_gb"].as_f64(), Some(1.0));
    assert_eq!(value["moe"], false);
    assert_eq!(value["sidecar_gb"].as_f64(), Some(0.0));
    assert_eq!(value["need_cpu_gb"].as_f64(), Some(4.64));
    assert_eq!(value["kv_cpu_label"], "q8_0");
    assert_eq!(kv_bytes_factor("Qwen_Qwen3.6-test.gguf"), 0.53125);
    assert_eq!(cpu_kv_bytes_factor("Qwen4-test.gguf"), 1.0);
}

#[test]
fn estimate_bills_moe_pinned_weights_and_sidecar() {
    let root = TempRoot::new();
    let models = root.models();
    let name = "dense-Q4_0.gguf";
    write_gguf(&models.join(name), &dense_metadata(true), 1_000_000_000);
    write_sized(&models.join("mtp-dense-Q4_0.gguf"), 1_000_000_000);
    let value = estimate(&models, name, 1024);
    assert_eq!(value["moe"], true);
    assert!((value["weights_pinned_gb"].as_f64().unwrap() - 1.0 / 3.0).abs() < 1e-12);
    assert_eq!(value["sidecar_gb"].as_f64(), Some(1.0));
    assert_eq!(value["need_gb"].as_f64(), Some(4.5));
    assert_eq!(value["need_cpu_gb"].as_f64(), Some(3.84));
}

#[test]
fn estimate_returns_the_empty_fallback_for_bad_gguf() {
    let root = TempRoot::new();
    let models = root.models();
    let name = "bad.gguf";
    fs::write(models.join(name), b"not a GGUF").unwrap();
    let value = estimate(&models, name, 1024);
    assert_eq!(value["model"], name);
    assert_eq!(value["ctx"], 1024);
    for field in [
        "need_gb",
        "weights_gb",
        "overhead_gb",
        "kv_gb_per_tok",
        "kv_gb_per_tok_fp16",
        "kv_cpu_gb_per_tok",
        "weights_pinned_gb",
        "moe",
        "sidecar_gb",
        "need_cpu_gb",
        "kv_cpu_label",
    ] {
        assert!(value[field].is_null(), "{field} should be null");
    }
}

#[test]
fn alias_completion_expected_and_related_files_match_reference() {
    let root = TempRoot::new();
    let models = root.models();
    let file = models.join("alpha-Q4_K_M.gguf");
    fs::write(&file, b"GGUFpayload").unwrap();
    assert_eq!(default_alias("alpha-Q4_K_M.gguf"), "alpha");
    assert_eq!(safe_alias("", "alpha-Q4_K_M.gguf").unwrap(), "alpha");
    assert_eq!(
        safe_alias(" ok:alias_1.x ", "alpha-Q4_K_M.gguf").unwrap(),
        "ok:alias_1.x"
    );
    assert!(safe_alias("bad alias", "alpha-Q4_K_M.gguf").is_err());
    assert_eq!(
        find_model_file(&models, "alpha")
            .unwrap()
            .file_name()
            .unwrap(),
        "alpha-Q4_K_M.gguf"
    );
    assert_eq!(
        find_model_file(&models, "alpha-Q4_K_M.gguf"),
        Some(file.clone())
    );
    assert!(find_model_file(&models, "missing").is_none());
    assert_eq!(gguf_magic(&file), Some(*b"GGUF"));
    assert!(check_complete(&models, "alpha-Q4_K_M.gguf").is_ok());
    save_expected(&models, "alpha-Q4_K_M.gguf", Some(100)).unwrap();
    let incomplete = check_complete(&models, "alpha-Q4_K_M.gguf").unwrap_err();
    assert_eq!(incomplete.status.as_u16(), 409);
    assert!(incomplete.detail.contains("still downloading"));
    save_expected(&models, "alpha-Q4_K_M.gguf", None).unwrap();
    assert!(check_complete(&models, "alpha-Q4_K_M.gguf").is_ok());
    assert_eq!(
        model_related_files(&models, "alpha-Q4_K_M.gguf"),
        vec![file]
    );
}

#[test]
fn opencode_context_sync_preserves_comments_and_other_models() {
    let root = TempRoot::new();
    let config = root.path.join("opencode.jsonc");
    fs::write(
        &config,
        r#"{
  // keep this comment
  "provider": {"x": {"models": {
    "model-a": {"limit": {"context": 111, "output": 2}},
    "model-b": {"limit": {"context": 222}}
  }}}
}"#,
    )
    .unwrap();
    let (ok, error) = process::sync_opencode_ctx_file(&config, "model-a", 262_144);
    assert!(ok && error.is_none());
    let text = fs::read_to_string(&config).unwrap();
    assert!(text.contains("// keep this comment"));
    assert!(text.contains("\"model-a\": {\"limit\": {\"context\": 262144"));
    assert!(text.contains("\"model-b\": {\"limit\": {\"context\": 222"));
    let (ok, error) = process::sync_opencode_ctx_file(&config, "missing", 1);
    assert!(!ok && error.is_none());
    let (ok, error) = process::sync_opencode_ctx_file(&root.path.join("nope.jsonc"), "a", 1);
    assert!(!ok && error.is_some());
}

#[tokio::test]
async fn job_registry_spawns_logs_and_cancels() {
    let root = TempRoot::new();
    let cfg = root.config();
    let registry = Arc::new(JobRegistry::new());
    let id = registry.spawn(
        "test",
        "echo".to_owned(),
        "sh".to_owned(),
        vec!["-c".to_owned(), "echo hello-job".to_owned()],
        JobCompletion::None,
    );
    let mut done = false;
    for _ in 0..100 {
        if let Some(job) = registry
            .list()
            .into_iter()
            .find(|job| job["id"].as_str() == Some(id.as_str()))
            && job["status"] != "running"
        {
            assert_eq!(job["status"], "done");
            assert_eq!(job["result"], "exit 0");
            assert!(
                job["log"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|line| line.as_str() == Some("hello-job"))
            );
            done = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert!(done, "job should finish");

    let id = registry.spawn(
        "cancel",
        "sleep".to_owned(),
        "sh".to_owned(),
        vec!["-c".to_owned(), "exec sleep 5".to_owned()],
        JobCompletion::None,
    );
    tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    assert_eq!(registry.cancel(&id, &cfg).await, Some(true));
    let mut cancelled = false;
    for _ in 0..100 {
        if let Some(job) = registry
            .list()
            .into_iter()
            .find(|job| job["id"].as_str() == Some(id.as_str()))
            && job["status"] != "running"
        {
            assert_eq!(job["status"], "error");
            assert_eq!(job["result"], "cancelled");
            cancelled = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert!(cancelled, "job should cancel");
    assert_eq!(registry.cancel("missing", &cfg).await, None);
}
