//! Dart, Swift, and Kotlin.
mod common;

use anchor_mcp::doc::Doc;
use anchor_mcp::review;
use common::{Bed, from};
use serde_json::json;

const DART: &str = "import 'dart:io';\n\n/// Doc.\n@immutable\nclass P<T> extends Q {\n  final int x;\n  static const y = 2, z = 3;\n  const P(this.x);\n  P.named(this.x) : super() {\n    print(x);\n  }\n  factory P.make() => P(1);\n  int get size => 1;\n  set size(int v) {}\n  // note\n  @override\n  Future<void> run() async {\n    await x;\n  }\n  bool operator ==(Object o) => true;\n  void _a();\n}\n\nclass A = B with C;\nmixin M on Q {\n  void mm() {}\n}\nextension E on String {\n  int len() => 1;\n}\nextension on int {\n  int z() => 1;\n}\nenum Color {\n  red;\n  String label() => 'x';\n}\ntypedef F = void Function(int);\nconst top = 1;\nString? nullable;\nint get g => 2;\nvoid main() {\n  run();\n}\n";
const SWIFT: &str = "import SwiftUI\n\n/// Doc.\n@MainActor\nfinal class C: NSObject {\n    let x: Int\n    @Published var a = 1\n    var size: Int { x + 1 }\n    init(x: Int) {\n        self.x = x\n    }\n    deinit { print(\"x\") }\n    // note\n    @objc\n    func run(_ a: Int) async throws -> Int {\n        return a\n    }\n    subscript(i: Int) -> Int { i }\n    #if DEBUG\n    func dbg() {}\n    #endif\n}\nstruct V: View {\n    var body: some View {\n        Text(\"a\")\n    }\n}\nenum E: String {\n    case red\n    func f() {}\n}\nextension V: Equatable {\n    static func == (l: V, r: V) -> Bool { true }\n    func ext() {}\n}\nextension Foo.Bar {\n    func q() {}\n}\nprotocol Pr {\n    associatedtype T\n    var v: Int { get }\n    func m()\n}\nactor A { }\ntypealias T = Int\nlet top = 1\nfunc free<T>(a: T) -> T {\n    a\n}\n";
const KOTLIN: &str = "package a.b\n\nimport x.y\n\n/** Doc. */\n@Serializable\ndata class D(val a: Int) : Base(a), I {\n    val x: Int = 1\n    var y: Int\n        get() = 1\n        private set\n    init {\n        print(a)\n    }\n    constructor(z: Long) : this(1)\n    // note\n    override fun run(a: Int): Int {\n        return a\n    }\n    fun one() = 1\n    companion object {\n        const val K = 1\n        fun make() {}\n    }\n}\nsealed interface S { fun m() }\nenum class Color(val v: Int) {\n    RED(1);\n    fun label() {}\n}\nobject O {\n    fun o() {}\n}\ntypealias T = Int\nfun List<String>?.ext(): Int { return 1 }\n@Composable\nfun Screen(vm: VM = viewModel()) {\n    Text(\"a\")\n}\n";

fn bed() -> Bed {
    Bed::new(&[("a.dart", DART), ("a.swift", SWIFT), ("a.kt", KOTLIN)])
}

fn names(b: &Bed, file: &str) -> String {
    let out = review::outline(&b.ws, &from(json!({"paths": [file], "map": true}))).unwrap();
    out.split_once(": ").unwrap().1.to_string()
}

#[test]
fn outline_of_mobile_languages() {
    let b = bed();
    assert_eq!(
        names(&b, "a.dart"),
        "P, P::x, P::y, P::P, P::named, P::make, P::size, P::size=, P::run, P::operator ==, P::_a, \
         A, M, M::mm, E, E::len, extension on int, extension on int::z, Color, Color::label, F, \
         top, nullable, g, main"
    );
    assert_eq!(
        names(&b, "a.swift"),
        "C, C::x, C::a, C::size, C::init, C::deinit, C::run, C::subscript, C::dbg, V, V::body, \
         E, E::f, extension V: Equatable, extension V: Equatable::==, extension V: Equatable::ext, \
         extension Foo.Bar, extension Foo.Bar::q, Pr, Pr::T, Pr::v, Pr::m, A, T, top, free"
    );
    assert_eq!(
        names(&b, "a.kt"),
        "D, D::x, D::y, D::init, D::constructor, D::run, D::one, D::Companion, D::Companion::K, D::Companion::make, \
         S, S::m, Color, Color::label, O, O::o, T, List::ext, Screen"
    );
    let out = review::outline(
        &b.ws,
        &from(json!({"paths": ["a.dart", "a.swift", "a.kt"]})),
    )
    .unwrap();
    assert!(
        out.contains("  15-19 @override Future<void> run() async"),
        "{out}"
    );
    assert!(
        out.contains("  13-17 @objc func run(_ a: Int) async throws -> Int"),
        "{out}"
    );
    assert!(out.contains("  9-11 var y: Int"), "{out}");
    assert!(
        out.contains("  16-19 override fun run(a: Int): Int"),
        "{out}"
    );
}

#[test]
fn mobile_symbols_have_the_names_of_the_language() {
    let b = bed();
    for (target, line) in [
        ("a.dart::P.named", "P.named(this.x)"),
        ("a.swift::V.ext", "func ext()"),
        (
            "a.swift::extension V: Equatable",
            "extension V: Equatable {",
        ),
        ("a.swift::Bar.q", "func q()"),
        ("a.kt::D.make", "fun make()"),
        ("a.kt::D::Companion::make", "fun make()"),
        ("a.kt::Companion.make", "fun make()"),
        ("a.kt::List.ext", "fun List<String>?.ext()"),
    ] {
        let out = b.read(json!([target]));
        assert!(out.contains(line), "{target}: {out}");
    }
}

#[test]
fn mobile_bodies() {
    let b = bed();
    let v = b.version("a.dart");
    b.edit(json!({"path": "a.dart", "version": v, "edits": [
        {"op": "replace_body", "at": "P.run", "text": "if (x) {\n  await y;\n}"},
        {"op": "delete", "at": "P.x"}]}))
        .unwrap();
    let text = b.text("a.dart");
    assert!(
        text.contains("run() async {\n    if (x) {\n      await y;\n    }\n  }\n"),
        "{text}"
    );
    assert!(!text.contains("final int x;"), "{text}");

    let v = b.version("a.swift");
    b.edit(json!({"path": "a.swift", "version": v, "edits": [
        {"op": "replace_body", "at": "V.body", "text": "Text(\"b\")\n    .bold()"},
        {"op": "replace_body", "at": "C.size", "text": "x + 2"}]}))
        .unwrap();
    let text = b.text("a.swift");
    assert!(
        text.contains(
            "    var body: some View {\n        Text(\"b\")\n            .bold()\n    }\n"
        ),
        "{text}"
    );
    assert!(
        text.contains("    var size: Int {\n        x + 2\n    }\n"),
        "{text}"
    );

    let v = b.version("a.kt");
    b.edit(json!({"path": "a.kt", "version": v, "edits": [
        {"op": "replace_body", "at": "Screen", "text": "Text(\"b\")"},
        {"op": "delete", "at": "D.y"}]}))
        .unwrap();
    let text = b.text("a.kt");
    assert!(
        text.contains("viewModel()) {\n    Text(\"b\")\n}\n"),
        "{text}"
    );
    assert!(
        text.contains("    val x: Int = 1\n    init {"),
        "the accessors go with the property: {text}"
    );
    for (file, at) in [("a.dart", "P.make"), ("a.kt", "D.one")] {
        let v = b.version(file);
        let e = b.edit(json!({"path": file, "version": v, "edits": [
            {"op": "replace_body", "at": at, "text": "2"}]}));
        assert!(e.unwrap_err().contains("no braces"), "{file}");
    }
}

#[test]
fn mobile_syntax_check() {
    let b = bed();
    for (file, at) in [("a.dart", "P.run"), ("a.swift", "C.run"), ("a.kt", "D.run")] {
        let v = b.version(file);
        let before = b.text(file);
        let e = b.edit(json!({"path": file, "version": v, "edits": [
            {"op": "replace_body", "at": at, "text": "if (a {"}]}));
        assert!(e.is_err(), "{file}");
        assert_eq!(b.text(file), before);
    }
}

/// `delete` of `a` must not delete `b`, and `substitute` must not change it.
#[test]
fn a_mobile_declaration_with_more_names() {
    for (file, text, want) in [
        (
            "a.dart",
            "int a = f(1), b = f(1);\n",
            "int a = f(2), b = f(1);\n",
        ),
        (
            "b.dart",
            "class C {\n  static const a = f(1), b = f(1);\n}\n",
            "class C {\n  static const a = f(2), b = f(1);\n}\n",
        ),
        (
            "a.swift",
            "let a: Int = f(1), b: Int = f(1)\n",
            "let a: Int = f(2), b: Int = f(1)\n",
        ),
    ] {
        let b = Bed::new(&[(file, text)]);
        let v = b.version(file);
        let e = b.edit(json!({"path": file, "version": v, "edits": [
            {"op": "delete", "at": "a"}]}));
        assert!(e.unwrap_err().contains("shares a line"), "{file}");
        b.edit(json!({"path": file, "version": v, "edits": [
            {"op": "substitute", "at": "a", "find": "f(1)", "text": "f(2)"}]}))
            .unwrap();
        assert_eq!(b.text(file), want);
    }
}

/// The members do not show the head of their extension.
#[test]
fn a_mobile_method_does_not_move_to_a_different_extension() {
    let swift = "extension S where T == Int {\n    func v() -> Int {\n        1\n    }\n}\n";
    let dart = "extension on List<int> {\n  int v() {\n    return 1;\n  }\n}\n";
    for (file, text, from, to) in [
        ("a.swift", swift, "Int {\n    func", "String {\n    func"),
        ("a.dart", dart, "List<int>", "List<bool>"),
    ] {
        let b = Bed::new(&[(file, text)]);
        let v = b.version(file);
        b.write(file, &text.replacen(from, to, 1));
        let e = b.edit(json!({"path": file, "version": v, "edits": [
            {"op": "replace_body", "at": "v", "text": "2"}]}));
        assert!(e.unwrap_err().contains("nothing written"), "{file}");
    }
}

/// As in `tests/edit.rs`: these grammars have a scanner with a state.
#[test]
fn mobile_incremental_parse_is_equal_to_a_full_parse() {
    let shape = |d: &Doc| -> Vec<String> {
        let p = d.parsed().unwrap();
        assert!(p.errors.is_empty());
        p.symbols.iter().map(|s| format!("{s:?}")).collect()
    };
    for (file, source, item) in [
        ("a.dart", DART, "final N# = '''\n${a}\n''';"),
        ("a.swift", SWIFT, "let N# = \"\"\"\n\\(a)\n\"\"\""),
        ("a.kt", KOTLIN, "val N# = \"\"\"\n${a}\n\"\"\""),
    ] {
        let b = Bed::new(&[(file, source)]);
        let path = b.ws.resolve(file).unwrap();
        let mut doc = b.ws.load(&path).unwrap();
        let symbols = &doc.parsed().unwrap().symbols;
        let names: Vec<String> = symbols.iter().map(|s| s.full_name()).collect();
        for (i, name) in names.iter().enumerate() {
            let next = &names[(i + 5) % names.len()];
            let item = item.replace('#', &i.to_string());
            let op = if i % 3 == 0 { "delete" } else { "insert_after" };
            let text = if i % 3 == 0 { "" } else { "\n// after" };
            let _ = b.edit(
                json!({"path": file, "version": format!("{:08x}", doc.version), "edits": [
                {"op": "insert_before", "at": name, "text": format!("// é {i}\n{item}\n")},
                {"op": op, "at": next, "text": text}]}),
            );
            doc = b.ws.load(&path).unwrap();
            let full = Doc::new(doc.raw(), &path);
            assert_eq!(shape(&doc), shape(&full), "{file} after edit {i}");
        }
        let count = doc.text.matches(" N").count();
        assert!(count > names.len() / 2, "{file}: {count}");
    }
}
