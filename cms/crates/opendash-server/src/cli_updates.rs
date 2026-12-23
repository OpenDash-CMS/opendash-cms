//! Offline Ed25519 key generation and feed index signing CLI (`opendash updates ...`).

use std::{
    ffi::OsString,
    io::Write as _,
    path::{Path, PathBuf},
};

use opendash_core::updates::MAX_UPDATE_INDEX_BYTES;

use crate::{
    secrets::create_private_file,
    updates::crypto::{keygen_ed25519, sign_updates_index_bytes},
};

fn flag_value(args: &[OsString], flag: &str) -> Option<String> {
    args.windows(2)
        .find(|w| w[0] == flag)
        .and_then(|w| w[1].to_str())
        .map(ToString::to_string)
}

fn has_flag(args: &[OsString], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
}

fn print_help() -> i32 {
    println!(
        "\
OpenDash Updates Publisher CLI

USAGE:
  opendash updates keygen --out-dir <dir> [--force] [--json]
  opendash updates sign-index --index <file> --key-file <pk8> --key-id <id> [--out <sig>] [--base-url <url>] [--protocol v1|v2] [--json]"
    );
    0
}

fn format_rust_byte_array(bytes: &[u8; 32]) -> String {
    let parts: Vec<String> = bytes.iter().map(|b| format!("0x{b:02x}")).collect();
    format!("[{}]", parts.join(", "))
}

fn write_atomic_bytes(dest: &Path, bytes: &[u8], private: bool, force: bool) -> Result<(), String> {
    if dest.exists() {
        if !force {
            return Err(format!(
                "Refusing to overwrite existing file without --force: {}",
                dest.display()
            ));
        }
        crate::secrets::ensure_no_reparse_or_symlink(dest)
            .map_err(|e| format!("Unsafe existing target {}: {}", dest.display(), e.1))?;
    }
    let parent = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    if private {
        crate::secrets::ensure_private_directory_tree(parent).map_err(|e| e.1.into_owned())?;
    } else {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create directory {}: {e}", parent.display()))?;
    }
    let tmp_name = format!(
        ".tmp-{}-{}",
        dest.file_name().and_then(|s| s.to_str()).unwrap_or("out"),
        crate::auth::generate_random_token()
    );
    let tmp_path = parent.join(tmp_name);
    let write_res = if private {
        create_private_file(&tmp_path)
            .map_err(|e| e.1.into_owned())
            .and_then(|mut file| {
                file.write_all(bytes)
                    .map_err(|e| format!("Failed writing {}: {e}", tmp_path.display()))?;
                file.sync_all()
                    .map_err(|e| format!("Failed syncing {}: {e}", tmp_path.display()))?;
                Ok(())
            })
    } else {
        std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&tmp_path)
            .map_err(|e| format!("Failed creating {}: {e}", tmp_path.display()))
            .and_then(|mut file| {
                file.write_all(bytes)
                    .map_err(|e| format!("Failed writing {}: {e}", tmp_path.display()))?;
                file.sync_all()
                    .map_err(|e| format!("Failed syncing {}: {e}", tmp_path.display()))?;
                Ok(())
            })
    };
    if let Err(err) = write_res {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err);
    }
    if dest.exists() && force {
        let _ = std::fs::remove_file(dest);
    }
    std::fs::rename(&tmp_path, dest).map_err(|e| {
        let _ = std::fs::remove_file(&tmp_path);
        format!("Failed promoting {}: {e}", dest.display())
    })
}

fn run_keygen(args: &[OsString]) -> i32 {
    let Some(out_dir_raw) = flag_value(args, "--out-dir") else {
        eprintln!("Usage: opendash updates keygen --out-dir <dir> [--force] [--json]");
        return 1;
    };
    let force = has_flag(args, "--force");
    let json_mode = has_flag(args, "--json");
    let out_dir = PathBuf::from(&out_dir_raw);
    let pk8_path = out_dir.join("ed25519.pk8");
    let pub_path = out_dir.join("ed25519.pub.hex");
    if (pk8_path.exists() || pub_path.exists()) && !force {
        eprintln!(
            "Key files already exist in {}; pass --force to overwrite.",
            out_dir.display()
        );
        return 1;
    }

    let (pkcs8, pub_arr, pub_hex) = match keygen_ed25519() {
        Ok(v) => v,
        Err(err) => {
            eprintln!("Error: {err}");
            return 1;
        }
    };
    let rust_array = format_rust_byte_array(&pub_arr);
    let pub_text = format!("{pub_hex}\n# Rust [u8; 32]: {rust_array}\n");

    if let Err(err) = write_atomic_bytes(&pk8_path, &pkcs8, true, force) {
        eprintln!("Error writing private key: {err}");
        return 1;
    }
    if let Err(err) = write_atomic_bytes(&pub_path, pub_text.as_bytes(), false, force) {
        eprintln!("Error writing public key hex: {err}");
        return 1;
    }

    if json_mode {
        println!(
            "{}",
            serde_json::json!({
                "ok": true,
                "private_key_path": pk8_path,
                "public_key_path": pub_path,
                "public_key_hex": pub_hex,
                "rust_bytes": rust_array,
            })
        );
    } else {
        println!("Private PKCS#8 key : {}", pk8_path.display());
        println!("Public key (hex)   : {pub_hex}");
        println!("Public key file    : {}", pub_path.display());
        println!("Rust [u8; 32]      : {rust_array}");
    }
    0
}

fn run_sign_index(args: &[OsString]) -> i32 {
    let Some(index_raw) = flag_value(args, "--index") else {
        eprintln!(
            "Usage: opendash updates sign-index --index <file> --key-file <pk8> --key-id <id> [--out <sig>] [--base-url <url>] [--protocol v1|v2] [--json]"
        );
        return 1;
    };
    let Some(key_raw) = flag_value(args, "--key-file") else {
        eprintln!("Missing required --key-file <pk8>.");
        return 1;
    };
    let Some(key_id) = flag_value(args, "--key-id") else {
        eprintln!("Missing required --key-id <id>.");
        return 1;
    };
    let json_mode = has_flag(args, "--json");
    let out_path =
        PathBuf::from(flag_value(args, "--out").unwrap_or_else(|| format!("{index_raw}.sig")));
    let base_url = match flag_value(args, "--base-url") {
        Some(raw) => match url::Url::parse(&raw) {
            Ok(url) => Some(url),
            Err(err) => {
                eprintln!("Invalid --base-url '{raw}': {err}");
                return 1;
            }
        },
        None => None,
    };

    let index_path = Path::new(&index_raw);
    let Ok(meta) = std::fs::metadata(index_path) else {
        eprintln!("Failed to stat index file {}", index_path.display());
        return 1;
    };
    if meta.len() > MAX_UPDATE_INDEX_BYTES as u64 {
        eprintln!(
            "Index file {} exceeds {} bytes.",
            index_path.display(),
            MAX_UPDATE_INDEX_BYTES
        );
        return 1;
    }
    let raw_index = match std::fs::read(index_path) {
        Ok(b) => b,
        Err(err) => {
            eprintln!("Failed to read index {}: {err}", index_path.display());
            return 1;
        }
    };
    let pkcs8 = match std::fs::read(&key_raw) {
        Ok(b) => b,
        Err(err) => {
            eprintln!("Failed to read key file {key_raw}: {err}");
            return 1;
        }
    };

    let result = match flag_value(args, "--protocol").as_deref() {
        Some("v2") => opendash_engine::updates::crypto_v2::sign(
            &raw_index,
            &pkcs8,
            &key_id,
            base_url.as_ref(),
        )
        .map(|(sig, i)| (sig, i.sequence, None, i.packages.len())),
        Some("v1") | None => {
            sign_updates_index_bytes(&raw_index, &pkcs8, &key_id, base_url.as_ref())
                .map(|(sig, i)| (sig, i.sequence, Some(i.expires_at), i.packages.len()))
        }
        _ => Err("Expected --protocol v1 or v2".to_string()),
    };
    let (sig_bytes, sequence, expires_at, packages) = match result {
        Ok(v) => v,
        Err(err) => {
            eprintln!("Error: {err}");
            return 1;
        }
    };

    if let Err(err) = write_atomic_bytes(&out_path, &sig_bytes, false, true) {
        eprintln!("Failed to write {}: {err}", out_path.display());
        return 1;
    }

    if json_mode {
        println!(
            "{}",
            serde_json::json!({
                "ok": true,
                "index": index_path,
                "sig": out_path,
                "key_id": key_id,
                "sequence": sequence,
                "expires_at": expires_at,
                "packages": packages,
            })
        );
    } else {
        println!(
            "Signed {} -> {} (key_id={}, sequence={}, packages={})",
            index_path.display(),
            out_path.display(),
            key_id,
            sequence,
            packages
        );
    }
    0
}

pub fn run(args: &[OsString]) -> i32 {
    if args.is_empty() || has_flag(args, "--help") || has_flag(args, "-h") {
        return print_help();
    }
    match args.first().and_then(|s| s.to_str()) {
        Some("keygen") => run_keygen(&args[1..]),
        Some("sign-index") => run_sign_index(&args[1..]),
        Some(other) => {
            eprintln!("Unknown `updates` subcommand '{other}'. Supported: keygen, sign-index");
            1
        }
        None => print_help(),
    }
}
