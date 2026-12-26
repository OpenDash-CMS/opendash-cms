use super::*;

#[test]
fn secret_store_enforces_acl_roundtrip_and_rejects_bad_ref() {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("opendash-secret-test-{nanos}"));
    let store = SecretStore::new(dir.join("smtp"));
    store.verify_native_acl().expect("native ACL probe");

    let r = store.write_smtp_secret("p@ssw0rd!").expect("write secret");
    assert_eq!(r.as_str().len(), 64);
    assert_eq!(store.read_smtp_secret(r.as_str()).unwrap(), "p@ssw0rd!");
    assert!(SecretRef::parse("../escape").is_err());
    assert!(SecretRef::parse("short").is_err());
    assert!(store.write_smtp_secret(&"a".repeat(1025)).is_err());

    store.remove_secret_blob(r.as_str());
    assert!(store.read_smtp_secret(r.as_str()).is_err());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn plugin_secret_store_roundtrip_limit_and_removal() {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("opendash-plugin-secret-test-{nanos}"));
    let store = SecretStore::for_plugin_dir(dir.join("plugins").join("acme"));

    let secret_ref = store
        .write_plugin_secret("plg-secret-value")
        .expect("write plugin secret");
    assert_eq!(secret_ref.as_str().len(), 64);
    assert_eq!(
        store.read_plugin_secret(secret_ref.as_str()).unwrap(),
        "plg-secret-value"
    );
    assert!(
        store
            .write_plugin_secret(&"x".repeat(MAX_PLUGIN_SECRET_BYTES + 1))
            .is_err()
    );

    store.remove_plugin_secret(secret_ref.as_str());
    assert!(store.read_plugin_secret(secret_ref.as_str()).is_err());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ensure_private_directory_tree_preserves_access_to_existing_and_new_children() {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("opendash-private-dir-children-test-{nanos}"));
    let nested = dir.join("nested");
    fs::create_dir_all(&nested).expect("create nested dir");
    let existing_child = nested.join("404.html");
    fs::write(&existing_child, b"<h1>404</h1>").expect("seed existing child");

    ensure_private_directory_tree(&dir).expect("ensure private dir tree");

    assert_eq!(
        fs::read(&existing_child).expect("read existing child after ACL"),
        b"<h1>404</h1>"
    );

    let new_child = nested.join("after.html");
    fs::write(&new_child, b"<h1>ok</h1>").expect("write new child after ACL");
    assert_eq!(
        fs::read(&new_child).expect("read new child after ACL"),
        b"<h1>ok</h1>"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ensure_private_directory_tree_and_file_work_on_long_and_mixed_slash_paths() {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("od-sec-long-{nanos}"));
    let deep_dir = root
        .join("themes/revisions")
        .join("a".repeat(90))
        .join("nested/sub/dir")
        .join("b".repeat(90))
        .join("c".repeat(45));
    assert!(
        deep_dir.as_os_str().len() > 260,
        "expected long path > MAX_PATH: {}",
        deep_dir.display()
    );

    ensure_private_directory_tree(&deep_dir).expect("ensure private dir tree on long mixed path");

    let file_path = deep_dir.join(format!(".copy-{}", "f".repeat(64)));
    let mut file = create_private_file(&file_path).expect("create private file on long path");
    std::io::Write::write_all(&mut file, b"long-acl-ok").expect("write private file");
    drop(file);

    verify_file_acl(&file_path).expect("verify private file ACL on long path");
    assert_eq!(
        fs::read(&file_path).expect("read long path file"),
        b"long-acl-ok"
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn wipe_bytes_zeroes_plaintext_buffer() {
    let mut secret = b"super-secret-material".to_vec();
    wipe_bytes(&mut secret);
    assert!(secret.iter().all(|&b| b == 0));
}
