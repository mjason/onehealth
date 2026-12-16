use oxc::{
    allocator::Allocator,
    codegen::Codegen,
    parser::Parser,
    semantic::SemanticBuilder,
    span::SourceType,
    transformer::{TransformOptions, Transformer},
};
use std::{
    fs,
    path::{Path, PathBuf},
};
fn compile(path: &Path) -> String {
    let mem = Allocator::default();
    let text = fs::read_to_string(path).unwrap();
    let parsed = Parser::new(&mem, &text, SourceType::tsx()).parse();
    assert!(
        parsed.diagnostics.is_empty(),
        "{path:?} {:?}",
        parsed.diagnostics
    );
    let mut program = parsed.program;
    let info = SemanticBuilder::new().build(&program);
    assert!(
        info.diagnostics.is_empty(),
        "{path:?} {:?}",
        info.diagnostics
    );
    let options = TransformOptions::default();
    let result = Transformer::new(&mem, path, &options)
        .build_with_scoping(info.semantic.into_scoping(), &mut program);
    assert!(
        result.diagnostics.is_empty(),
        "{path:?} {:?}",
        result.diagnostics
    );
    Codegen::new()
        .build(&program)
        .code
        .replace("react/jsx-runtime", "./react.js")
}
fn main() {
    println!("cargo:rerun-if-changed=ui/src");
    println!("cargo:rerun-if-changed=ui/react");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    for (src, dst) in [
        ("main", "app"),
        ("Center", "Center"),
        ("icons", "icons"),
        ("Track", "Track"),
        ("AssistantUI", "AssistantUI"),
        ("CodeBlock", "CodeBlock"),
        ("Markdown", "Markdown"),
    ] {
        fs::write(
            out.join(format!("{dst}.js")),
            compile(Path::new(&format!("ui/src/{src}.tsx"))),
        )
        .unwrap();
    }
    // React publishes CommonJS production files. Wrap only its fixed module graph.
    let mut js =
        String::from("const modules = Object.create(null);const require = key => modules[key];\n");
    for name in [
        "react",
        "react-jsx-runtime",
        "scheduler",
        "react-dom",
        "react-dom-client",
    ] {
        let body = fs::read_to_string(format!("ui/react/{name}.production.js")).unwrap();
        js.push_str(&format!(
            "(function(exports){{\n{body}\n}})(modules['{name}']={{}});\n"
        ));
    }
    js.push_str("export const {useState,useEffect,useLayoutEffect,useRef,useMemo,memo,Fragment}=modules.react;export const {jsx,jsxs}=modules['react-jsx-runtime'];export const {createRoot}=modules['react-dom-client'];");
    fs::write(out.join("react.js"), js).unwrap();
}
