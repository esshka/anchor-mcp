//! C++.
mod common;

use anchor_mcp::doc::Doc;
use anchor_mcp::review;
use common::{Bed, from};
use serde_json::json;

const CPP: &str = r#"#pragma once
#define LIMIT 4
class Later;
/// Doc.
struct A : B {
    int x = 1, y;
    enum Kind : int { Dust, Fire } kind = Dust;
    enum : int { P };
    A(vec3 at = {}) : x(1) {}
    ~A();
    // note
    void run(vec3 at = {}) const;
    bool operator == (const A& a) const { return true; }
    explicit operator bool() const { return x; }
    struct In {
        int q;
    };
    float A::*unknown;
};
namespace a::b {
template <class T>
T* Foo<T>::In::bar(int a) const {
    return 0;
}
namespace {
int hidden;
}
}
extern "C" {
int h();
}
void A::run(vec3 at) const {
    go();
}
template <class T> struct V {
    void m() {}
};
template <> struct V<int> {};
typedef unsigned I;
using J = int;
void (*callback)(int);
#ifdef _WIN32
int wide;
#else
int narrow;
#endif
float A::*member;
"#;

fn bed() -> Bed {
    Bed::new(&[("a.cpp", CPP)])
}

#[test]
fn outline_of_cpp() {
    let b = bed();
    let out = review::outline(&b.ws, &from(json!({"paths": ["a.cpp"], "map": true}))).unwrap();
    assert_eq!(
        out.split_once(": ").unwrap().1,
        "LIMIT, A, A::x, A::Kind, A::A, A::~A, A::run, A::operator==, A::operator bool, A::In, \
         A::In::q, a::b, a::b::Foo::In::bar, a::b::hidden, h, A::run, V, V::m, V<int>, I, J, \
         callback, wide, narrow, member"
    );
    let out = review::outline(&b.ws, &from(json!({"paths": ["a.cpp"]}))).unwrap();
    assert!(out.contains("4-19 struct A : B"), "{out}");
    assert!(
        out.contains("template <class T> T* Foo<T>::In::bar(int a) const"),
        "{out}"
    );
}

#[test]
fn cpp_symbols_have_the_names_of_the_language() {
    let b = bed();
    for (target, line) in [
        ("a.cpp::b::Foo::In::bar", "T* Foo<T>::In::bar"),
        ("a.cpp::A::operator==", "bool operator == "),
        ("a.cpp::A::~A", "~A();"),
        ("a.cpp::A::Kind", "enum Kind : int"),
        ("a.cpp::A::In", "    };"),
    ] {
        let out = b.read(json!([target]));
        assert!(out.contains(line), "{target}: {out}");
    }
}

#[test]
fn cpp_edits() {
    let b = bed();
    let v = b.version("a.cpp");
    b.edit(json!({"path": "a.cpp", "version": v, "edits": [
        {"op": "replace_body", "at": "bar", "text": "if (a) {\n    return 1;\n}\nreturn 0;"},
        {"op": "replace_body", "at": "V::m", "text": "go();"},
        {"op": "delete", "at": "A::In"}]}))
        .unwrap();
    let text = b.text("a.cpp");
    for want in [
        "bar(int a) const {\n    if (a) {\n        return 1;\n    }\n    return 0;\n}\n",
        "    void m() {\n        go();\n    }\n};\n",
        // The `;` goes with the type.
        "{ return x; }\n    float A::*unknown;",
    ] {
        assert!(text.contains(want), "{want}: {text}");
    }
}

/// A declaration and its definition have the same name.
#[test]
fn an_ambiguous_cpp_name_is_rejected() {
    let b = bed();
    let v = b.version("a.cpp");
    let e = b.edit(json!({"path": "a.cpp", "version": v, "edits": [
        {"op": "replace_body", "at": "A::run", "text": "stop();"}]}));
    assert!(e.unwrap_err().contains("ambiguous"));
}

#[test]
fn a_cpp_declaration_with_more_names() {
    let b = bed();
    for at in ["A::x", "A::Kind"] {
        let v = b.version("a.cpp");
        let e = b.edit(json!({"path": "a.cpp", "version": v, "edits": [
            {"op": "delete", "at": at}]}));
        assert!(e.unwrap_err().contains("shares a line"), "{at}");
    }
}

#[test]
fn cpp_syntax_check() {
    let b = Bed::new(&[("a.cpp", "void f() {\n    go();\n}\n")]);
    let edit = |text: &str| {
        let v = b.version("a.cpp");
        b.edit(json!({"path": "a.cpp", "version": v, "edits": [
            {"op": "replace_body", "at": "f", "text": text}]}))
    };
    let before = b.text("a.cpp");
    assert!(edit("if (a {").is_err());
    assert_eq!(b.text("a.cpp"), before);
    // The grammar has a false error for each of these lines.
    edit("auto g = [](vec3 at = {}) {};\nenum : int { P };").unwrap();
}

/// Also with the false errors, after which the parser must read the full file again.
#[test]
fn cpp_incremental_parse_is_equal_to_a_full_parse() {
    let shape = |d: &Doc| -> Vec<String> {
        let symbols = &d.parsed().unwrap().symbols;
        symbols.iter().map(|s| format!("{s:?}")).collect()
    };
    let clean = "struct S {\n    int a;\n    void f() {\n        go();\n    }\n};\nint g() {\n    return 1;\n}\n";
    for source in [clean, CPP] {
        let b = Bed::new(&[("a.cpp", source)]);
        let path = b.ws.resolve("a.cpp").unwrap();
        let mut done = 0;
        for i in 1..=source.lines().count() {
            let (v, at) = (b.version("a.cpp"), b.at("a.cpp", i));
            let text = format!("// é {i}\nconst char* n{i} = R\"(\n}}\n)\";");
            let edits = json!([{"op": "insert_after", "at": at, "text": text}]);
            let edit = b.edit(json!({"path": "a.cpp", "version": v, "edits": edits}));
            done += usize::from(edit.is_ok());
            let doc = b.ws.load(&path).unwrap();
            assert_eq!(shape(&doc), shape(&Doc::new(doc.raw(), &path)), "line {i}");
        }
        assert!(done > 5, "{done}");
    }
}
