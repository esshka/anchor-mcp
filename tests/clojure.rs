mod common;
use anchor_mcp::review;
use common::{Bed, from};
use serde_json::{Value, json};

const CLJ: &str = r#"(ns shop.cart
  (:require [clojure.test :as t]))

(def ^:private limit 3) ; max

;; Adds it.
(defn add
  "Adds an item.
  Returns the cart."
  {:added "1.0"}
  [cart item] ; why
  (conj cart item))

(defn- size
  ([c] (size c 0))
  ([c n] (+ n (count c))))

(defmacro twice [x] `(do ~x ~x))
(defmulti area :shape)
(defmethod area :circle [{:keys [r]}]
  (* r r))
(defmethod area ::rect named [_] 1)
(defprotocol Store
  (save! [this]))
(defrecord Mem [items]
  Store
  (save! [_] items))
(deftype Box [x])
(t/deftest add-test
  (t/is (= [1] (add [] 1))))
#?(:clj (def host :jvm)
   :cljs (def host :js))
(let [n 1]
  (defn next-n [] n)
  nil)
(s/defn typed :- [Int] [x] x)
(comment (def scratch 1))
#_(def gone 1)
(defroutes app)
"#;

fn outline(b: &Bed, map: bool) -> String {
    review::outline(&b.ws, &from(json!({"paths": ["a.clj"], "map": map}))).unwrap()
}

fn edited(text: &str, edit: Value) -> Result<String, String> {
    let b = Bed::new(&[("a.clj", text)]);
    let v = b.version("a.clj");
    b.edit(json!({"path": "a.clj", "version": v, "edits": [edit]}))?;
    Ok(b.text("a.clj"))
}

fn body(text: &str, at: &str, new: &str) -> Result<String, String> {
    edited(text, json!({"op": "replace_body", "at": at, "text": new}))
}

#[test]
fn outline_shows_the_known_definitions() {
    let b = Bed::new(&[("a.clj", CLJ)]);
    assert_eq!(
        outline(&b, true),
        "a.clj: limit, add, size, twice, area, area :circle, area ::rect, Store, Mem, Box, \
         add-test, host, host, next-n, typed"
    );
    let out = outline(&b, false);
    for row in [
        "\n4-4 (def ^:private limit 3)\n",
        "\n6-12 (defn add {:added \"1.0\"} [cart item]\n",
        "\n14-16 (defn- size\n",
        "\n20-21 (defmethod area :circle [{:keys [r]}]\n",
    ] {
        assert!(out.contains(row), "{row}{out}");
    }
    let out = b.read(json!(["a.clj::area ::rect"]));
    assert!(out.contains("named [_] 1"), "{out}");
}

#[test]
fn each_file_type_has_symbols() {
    for file in ["a.clj", "a.cljs", "a.cljc", "a.bb"] {
        let b = Bed::new(&[(file, "#!/usr/bin/env bb\n(def x 1)\n")]);
        let v = b.version(file);
        let edit = json!({"op": "replace", "at": "x", "text": "(def x 2)"});
        b.edit(json!({"path": file, "version": v, "edits": [edit]}))
            .unwrap();
        assert_eq!(b.text(file), "#!/usr/bin/env bb\n(def x 2)\n");
    }
}

#[test]
fn replace_body_keeps_the_head_and_the_last_paren() {
    let out = body(CLJ, "add", "(-> cart\n    (conj item))").unwrap();
    assert!(
        out.contains("  [cart item]\n  (-> cart\n      (conj item)))\n\n(defn- size"),
        "{out}"
    );
    let out = body(CLJ, "size", "([c] 1)\n([c n] 2)").unwrap();
    assert!(
        out.contains("(defn- size\n  ([c] 1)\n  ([c n] 2))\n"),
        "{out}"
    );
    let out = body(CLJ, "area :circle", "0").unwrap();
    assert!(out.contains("(defmethod area :circle [{:keys [r]}]\n  0)\n"));
    let out = body(CLJ, "area ::rect", "2").unwrap();
    assert!(out.contains("(defmethod area ::rect named [_]\n  2)\n"));
    let out = body(CLJ, "add-test", "(t/is true)").unwrap();
    assert!(out.contains("(t/deftest add-test\n  (t/is true))\n"));
    assert_eq!(
        body("(defn f [])\n", "f", "1").unwrap(),
        "(defn f []\n  1)\n"
    );
    // A string alone is the value, not a docstring.
    let out = body("(deftest f \"a\")\n", "f", "1").unwrap();
    assert_eq!(out, "(deftest f\n  1)\n");
}

#[test]
fn a_form_with_an_unknown_shape_has_no_body() {
    // `[Int]` is a type here, not the parameters.
    for at in ["typed", "limit", "Mem"] {
        assert!(body(CLJ, at, "1").unwrap_err().contains("no body"), "{at}");
    }
}

#[test]
fn bad_brackets_are_a_syntax_error() {
    for bad in [
        "(inc x",
        "(inc x))",
        "[x)",
        "x ; the last paren is in the comment",
    ] {
        let e = body("(defn f [x] x)\n(def y 1)\n", "f", bad).unwrap_err();
        assert!(e.contains("new syntax error"), "{bad}: {e}");
    }
}

#[test]
fn delete_keeps_the_other_code_on_the_line() {
    let delete = |text, at| edited(text, json!({"op": "delete", "at": at}));
    assert_eq!(
        delete(";; doc\n(def a 1), ;; note\n(def b 2)\n", "a").unwrap(),
        "(def b 2)\n"
    );
    for (text, at) in [
        ("(def a 1) (def b 2)\n", "a"),
        ("(def a 1) (def b 2)\n", "b"),
        ("(do\n  (def a 1))\n", "a"),
        ("(def a 1) #_x\n", "a"),
        ("#_\n(do (def a 1))\n#?(:clj (def b 1))\n", "b"),
    ] {
        assert!(delete(text, at).unwrap_err().contains("shares"), "{text}");
    }
}

#[test]
fn substitute_matches_full_clojure_names() {
    let text =
        "(def user 1)\n[user user-id user? *user* ->user user' user# 'user @user a/user (user)]\n";
    let edit = json!({"op": "substitute", "at": "*", "find": "user", "text": "u"});
    assert_eq!(
        edited(text, edit).unwrap(),
        "(def u 1)\n[u user-id user? *user* ->user user' user# 'u @u a/u (u)]\n"
    );
    let edit = json!({"op": "substitute", "at": "*", "find": "user?", "text": "ok?"});
    assert!(edited(text, edit).unwrap().contains("user-id ok? *user*"));
}

#[test]
fn equal_names_are_ambiguous() {
    let e = edited(CLJ, json!({"op": "delete", "at": "host"})).unwrap_err();
    assert!(e.contains("ambiguous"), "{e}");
}
