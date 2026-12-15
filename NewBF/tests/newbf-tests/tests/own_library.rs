//! A driver's own library (`newbf_corlib::add_library`): a program that says
//! `using` its namespace has it among its files, as `System.Linq`; one that
//! does not has not.

use newbf_tests::run::run_named;

const SHAPES: &str = "namespace Shapes.Extra;\n\nusing System;\n\npublic static class Area\n{\n\tpublic static int Square(int side) => side * side;\n\tpublic static int Of(StringView name) => name.Length;\n}\n";

fn added() {
    newbf_corlib::add_library("Shapes.Extra", "ShapesExtra.bf", SHAPES);
    // (A second time is nothing, and so is System.Linq's namespace.)
    newbf_corlib::add_library("Shapes.Extra", "ShapesExtra.bf", "nothing that compiles");
    newbf_corlib::add_library("System.Linq", "Other.bf", "nothing that compiles");
}

#[test]
fn a_program_that_names_it_has_it() {
    added();
    let src = "using System;\nusing Shapes.Extra;\nusing System.Linq;\n\nclass Program\n{\n\tpublic static int32 Main()\n\t{\n\t\tint[] all = scope .(1, 2, 3);\n\t\treturn (int32)(Area.Square(6) + Area.Of(\"four\") + all.Sum());\n\t}\n}\n";
    assert_eq!(run_named(src, "own.bf"), 36 + 4 + 6);
    let names: Vec<_> = newbf_corlib::libraries().iter().map(|(ns, ..)| *ns).collect();
    assert_eq!(names, ["System.Linq", "Shapes.Extra"]);
}

#[test]
fn one_that_does_not_has_not() {
    added();
    let src = "using System;\n\nclass Program\n{\n\tpublic static int32 Main() => 7;\n}\n\nnamespace Mine\n{\n\tclass Area { }\n}\n";
    assert_eq!(run_named(src, "plain.bf"), 7);
}
