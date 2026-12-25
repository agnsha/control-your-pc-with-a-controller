//! The tests replace the lowest layer of the controller library with one that
//! pretends to be a controller. The linker takes the first of the two.
fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "linux") {
        println!("cargo::rustc-link-arg-tests=-Wl,-z,muldefs");
    }
}
