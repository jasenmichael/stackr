fn main() {
    // include_dir! does not track new files on stable; make cargo rebuild when assets change.
    println!("cargo:rerun-if-changed=core-apps");
    println!("cargo:rerun-if-changed=skills");
}
