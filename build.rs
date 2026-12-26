include!("recursos.rs");
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=recursos.rs");
    // Quien use Colibrí como librería pone sus propios recursos
    if std::env::var_os("CARGO_FEATURE_APP").is_some() {
        recursos("assets/colibri.ico", false);
    }
}
