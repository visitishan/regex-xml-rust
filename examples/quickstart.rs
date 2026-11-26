use regex_xml::RegexmlExt;

fn main() {
    let text = "<user><name>Alice</name></user>";
    let name = text.tagvalue("user/name");
    println!("name = {}", name.as_str_or("N/A"));
}
