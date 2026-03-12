use insta::assert_json_snapshot;
use sourcepawn_studio::fixture::goto_declaration;

/// From a function definition in .sp, go to the forward declaration in .inc.
#[test]
fn forward_from_definition() {
    assert_json_snapshot!(goto_declaration(
        r#"
%! main.sp
#include "inc.inc"
public void OnPluginStart() {}
              |
              ^

%! inc.inc
forward void OnPluginStart();
"#,
    ));
}

/// From a call site in .sp, go to the forward declaration in .inc.
#[test]
fn forward_from_call_site() {
    assert_json_snapshot!(goto_declaration(
        r#"
%! main.sp
#include "inc.inc"
public void OnPluginStart() {
    OnMapStart();
         |
         ^
}
public void OnMapStart() {}

%! inc.inc
forward void OnPluginStart();
forward void OnMapStart();
"#,
    ));
}

/// From a call site in .sp, go to the native declaration in .inc.
#[test]
fn native_from_call_site() {
    assert_json_snapshot!(goto_declaration(
        r#"
%! main.sp
#include "inc.inc"
void bar() {
    Foo();
     |
     ^
}

%! inc.inc
native int Foo();
"#,
    ));
}

/// When the cursor is already on the forward declaration, return the forward itself.
#[test]
fn forward_on_declaration() {
    assert_json_snapshot!(goto_declaration(
        r#"
%! main.sp
forward void OnPluginStart();
               |
               ^
"#,
    ));
}

/// Fallback: no forward/native exists, returns the definition.
#[test]
fn fallback_to_definition() {
    assert_json_snapshot!(goto_declaration(
        r#"
%! main.sp
void Foo() {}
void bar() {
    Foo();
     |
     ^
}
"#,
    ));
}
