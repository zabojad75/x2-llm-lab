use std::{
    path::{Path, PathBuf},
    process::Command,
};

fn repository_root() -> PathBuf {
    // CARGO_MANIFEST_DIR is panel-rs/crates/gguf; go up to the repository.
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .expect("gguf crate has a repository root")
        .to_path_buf()
}

#[test]
fn matches_python_for_the_tev1_model() {
    let root = repository_root();
    let relative_model = "models/tev1-0.8b-q8_0.gguf";
    let model = root.join(relative_model);
    if !model.is_file() {
        // Large models are not required for the unit-test suite on other
        // machines; the parity check runs whenever this model is available.
        eprintln!("skipping Python parity check: {relative_model} is unavailable");
        return;
    }

    let python = Command::new("python3")
        .arg("scripts/gguf_types.py")
        .arg(relative_model)
        .current_dir(&root)
        .output()
        .expect("run the Python reference script");
    assert!(
        python.status.success(),
        "Python reference failed: {}",
        String::from_utf8_lossy(&python.stderr)
    );

    let rust = Command::new(env!("CARGO_BIN_EXE_llmnpu-gguf"))
        .arg(relative_model)
        .current_dir(&root)
        .output()
        .expect("run the Rust gguf binary");
    assert!(
        rust.status.success(),
        "Rust gguf binary failed: {}",
        String::from_utf8_lossy(&rust.stderr)
    );

    assert_eq!(
        String::from_utf8(rust.stdout).unwrap(),
        String::from_utf8(python.stdout).unwrap()
    );
}

#[test]
fn derives_real_nemochonk_metadata_when_available() {
    let model = repository_root().join("models/NemoChonk-Nano-95B-A7B-Preview-UD-IQ2_XXS.gguf");
    if !model.is_file() {
        eprintln!("skipping real NemoChonk derived-metadata check: model is unavailable");
        return;
    }
    let derived = llmnpu_gguf::read_derived_metadata(model).unwrap();
    assert_eq!(derived.kv_bytes_per_token_fp16, Some(8192));
    assert!(derived.is_moe);
}
