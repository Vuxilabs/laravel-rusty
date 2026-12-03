fn main() {
    println!("cargo::rerun-if-changed=server");
    println!("cargo::rerun-if-changed=app/views");
}
