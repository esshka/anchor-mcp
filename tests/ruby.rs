mod common;
use anchor_mcp::review;
use common::{Bed, from};
use serde_json::{Value, json};

const RB: &str = r#"# frozen_string_literal: true
module Shop
  # The first member.
  class Cart::Item < Base
    LIMIT = 3
    TEXT = <<~SQL
      select 1
    SQL
    Point = Struct.new(:x) do
      def sum; x; end
    end

    # Saves it.
    def save(a, b = 1) # why
      # lead
      run
    rescue Error => e
      nil
    end

    def self.make = new
    def ok? = true
    def name=(v)
    end
    class << self
      def build
        1
      end
    end
    private def hidden
      2
    end
    included do
      def inside; end
    end
  end
end
"#;

fn outline(b: &Bed, map: bool) -> String {
    review::outline(&b.ws, &from(json!({"paths": ["a.rb"], "map": map}))).unwrap()
}

fn edited(text: &str, edit: Value) -> Result<String, String> {
    let b = Bed::new(&[("a.rb", text)]);
    let v = b.version("a.rb");
    b.edit(json!({"path": "a.rb", "version": v, "edits": [edit]}))?;
    Ok(b.text("a.rb"))
}

#[test]
fn outline_shows_the_symbols() {
    let b = Bed::new(&[("a.rb", RB)]);
    let names = outline(&b, true).replace("Shop::Cart::Item", "I");
    assert_eq!(
        names,
        "a.rb: Shop, I, I::LIMIT, I::TEXT, I::Point, I::Point::sum, I::save, I::make, I::ok?, \
         I::name=, I::build, I::hidden, I::inside"
    );
    let out = outline(&b, false);
    for row in [
        "\n2-37 module Shop\n",
        " 3-36 class Cart::Item < Base\n",
        " 6-8 TEXT = <<~SQL\n",
        " 13-19 def save(a, b = 1)\n",
        " 30-32 private def hidden\n",
    ] {
        assert!(out.contains(row), "{row}{out}");
    }
}

#[test]
fn ruby_names_find_the_method() {
    let b = Bed::new(&[("a.rb", RB)]);
    for name in ["Item#save", "Item.save", "Cart::Item#save", "save"] {
        let out = b.read(json!([format!("a.rb::{name}")]));
        assert!(out.contains("Shop::Cart::Item::save"), "{name}: {out}");
    }
}

#[test]
fn replace_body_keeps_the_head_and_the_end() {
    let body = |at, text| edited(RB, json!({"op": "replace_body", "at": at, "text": text}));
    let out = body("Item#save", "  go\nrescue Other\n  1").unwrap();
    assert!(
        out.contains(
            "    def save(a, b = 1) # why\n      go\n    rescue Other\n      1\n    end\n"
        ),
        "{out}"
    );
    let out = body("Item#name=", "@name = v").unwrap();
    assert!(out.contains("    def name=(v)\n      @name = v\n    end\n"));
    let out = body("Point#sum", "x + 1").unwrap();
    assert!(out.contains("      def sum\n        x + 1\n      end\n"));
    let out = body("hidden", "3").unwrap();
    assert!(out.contains("    private def hidden\n      3\n    end\n"));
    let out = body("Point", "def zero = 0").unwrap();
    assert!(out.contains("    Point = Struct.new(:x) do\n      def zero = 0\n    end\n"));
    assert!(body("ok?", "false").unwrap_err().contains("no body"));
    let out = edited(
        "def a\nrescue E\n  1\nend\n",
        json!({"op": "replace_body", "at": "a", "text": "2"}),
    );
    assert_eq!(out.unwrap(), "def a\n  2\nend\n");
}

#[test]
fn a_heredoc_belongs_to_its_symbol() {
    let delete = |text, at| edited(text, json!({"op": "delete", "at": at}));
    let text = "A = [<<~X, <<~Y].freeze # note\n  one\nX\n  two\nY\nB = 1\n";
    assert_eq!(delete(text, "A").unwrap(), "B = 1\n");
    let text = "private def a = <<~X\n  one\nX\nB = 1\n";
    assert_eq!(delete(text, "a").unwrap(), "B = 1\n");
    // The other code on the line must stay.
    let text = "A = <<~X; B = 1\n  one\nX\n";
    assert!(delete(text, "A").unwrap_err().contains("shares"));
    assert!(delete("A = 1; B = <<~X\n  one\nX\n", "A").is_err());
}

#[test]
fn comments_and_shared_lines() {
    let delete = |text, at| edited(text, json!({"op": "delete", "at": at}));
    // The first member has its comment outside the body node.
    assert_eq!(
        delete("class A\n  # doc\n  def a; end\n  B = 1 # x\nend\n", "a").unwrap(),
        "class A\n  B = 1 # x\nend\n"
    );
    assert_eq!(
        delete("class A # note\n  def a; end\nend\n", "a").unwrap(),
        "class A # note\nend\n"
    );
    assert_eq!(
        delete(
            "#!/usr/bin/env ruby\n# frozen_string_literal: true\n# doc\nclass A; end\nB = 1 # x\n",
            "A"
        )
        .unwrap(),
        "#!/usr/bin/env ruby\n# frozen_string_literal: true\nB = 1 # x\n"
    );
    for (text, at) in [
        ("A, B = 1, 2\n", "A"),
        ("A = B = 1\n", "A"),
        ("def a; end; def b; end\n", "a"),
    ] {
        assert!(delete(text, at).unwrap_err().contains("shares"), "{text}");
    }
}

#[test]
fn a_class_method_and_an_instance_method_with_one_name_are_ambiguous() {
    let text = "class A\n  def self.x = 1\n  def x = 2\nend\n";
    let e = edited(text, json!({"op": "delete", "at": "A#x"})).unwrap_err();
    assert!(
        e.contains("ambiguous: A::x 2:") && e.contains("A::x 3:"),
        "{e}"
    );
}

#[test]
fn a_missing_end_is_a_syntax_error() {
    let e = edited(
        RB,
        json!({"op": "replace_body", "at": "build", "text": "if x"}),
    );
    assert!(e.unwrap_err().contains("new syntax error"));
}
