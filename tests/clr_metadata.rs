use std::collections::HashSet;

use pe_vm::PeFile;

fn load_webpdf() -> Vec<u8> {
    std::fs::read("debug/exe/WebPDF20/WebPDF.exe").expect("WebPDF.exe fixture missing")
}

#[test]
fn parses_clr_metadata_root_and_streams() {
    let image = load_webpdf();
    let pe = PeFile::parse(&image).expect("parse PE");
    let metadata = pe
        .clr_metadata(&image)
        .expect("parse CLR metadata")
        .expect("missing CLR metadata");

    assert_eq!(metadata.root.signature, 0x424A_5342);
    assert!(metadata.root.version.contains("v2.0"));
    assert!(metadata.stream("#Strings").is_some());
    assert!(metadata.stream("#~").is_some() || metadata.stream("#-").is_some());
    assert!(metadata.tables.is_some());
}

#[test]
fn parses_clr_assembly_refs() {
    let image = load_webpdf();
    let pe = PeFile::parse(&image).expect("parse PE");
    let metadata = pe
        .clr_metadata(&image)
        .expect("parse CLR metadata")
        .expect("missing CLR metadata");

    let refs = metadata.assembly_refs(&image).expect("assembly refs");
    let names: HashSet<_> = refs.iter().map(|r| r.name.as_str()).collect();
    assert!(names.contains("mscorlib"));
}

#[test]
fn resolves_entrypoint_method() {
    let image = load_webpdf();
    let pe = PeFile::parse(&image).expect("parse PE");
    let metadata = pe
        .clr_metadata(&image)
        .expect("parse CLR metadata")
        .expect("missing CLR metadata");
    let clr = pe
        .directories
        .clr
        .as_ref()
        .expect("missing CLR directory");

    let method = metadata
        .method_def_by_token(&image, clr.entry_point_token)
        .expect("entry method");
    assert!(method.rva != 0);
    assert!(!method.signature.is_empty());
    assert!(!method.name.is_empty());
}

#[test]
fn reads_memberref_row() {
    let image = load_webpdf();
    let pe = PeFile::parse(&image).expect("parse PE");
    let metadata = pe
        .clr_metadata(&image)
        .expect("parse CLR metadata")
        .expect("missing CLR metadata");
    let tables = metadata.tables.as_ref().expect("missing tables");
    if tables.row_counts.get(0x0A).copied().unwrap_or(0) == 0 {
        return;
    }
    let member = metadata.member_ref(&image, 1).expect("memberref");
    assert!(!member.name.is_empty());
}

#[test]
fn parses_manifest_resources() {
    let image = load_webpdf();
    let pe = PeFile::parse(&image).expect("parse PE");
    let metadata = pe
        .clr_metadata(&image)
        .expect("parse CLR metadata")
        .expect("missing CLR metadata");

    let resources = metadata
        .manifest_resources(&image)
        .expect("manifest resources");
    if let Some(first) = resources.first() {
        let _ = metadata
            .manifest_resource_bytes(&pe, &image, &first.name)
            .expect("manifest resource bytes");
    }
}
