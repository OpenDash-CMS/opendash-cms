fn main() {
    // sqlx::migrate! tracks existing files, but a new migration is not in
    // the previous build's dependency list. Watch the directory as well.
    println!("cargo:rerun-if-changed=../../migrations");
}
