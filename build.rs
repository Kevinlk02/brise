fn main() {
    // Les DLL de Windows ne viennent que de System32 : un fichier piégé posé à côté de l'installateur, dans « Téléchargements », n'est jamais chargé.
    println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    tauri_build::build()
}
