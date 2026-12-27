#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Text(String),
    Branch(Vec<(String, Node)>),
}

impl Node {
    pub fn empty() -> Node {
        Node::Branch(Vec::new())
    }

    pub fn get(&self, key: &str) -> Option<&Node> {
        match self {
            Node::Branch(pairs) => pairs
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(key))
                .map(|(_, v)| v),
            Node::Text(_) => None,
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Node::Text(value) => Some(value),
            Node::Branch(_) => None,
        }
    }

    pub fn set(&mut self, key: &str, value: &str) {
        if let Node::Branch(pairs) = self {
            if let Some(slot) = pairs.iter_mut().find(|(k, _)| k.eq_ignore_ascii_case(key)) {
                slot.1 = Node::Text(value.to_string());
            } else {
                pairs.push((key.to_string(), Node::Text(value.to_string())));
            }
        }
    }

    pub fn branch(&mut self, key: &str) -> &mut Node {
        if !matches!(self, Node::Branch(_)) {
            *self = Node::empty();
        }
        let Node::Branch(pairs) = self else {
            unreachable!()
        };
        let index = match pairs.iter().position(|(k, _)| k.eq_ignore_ascii_case(key)) {
            Some(at) => {
                if !matches!(pairs[at].1, Node::Branch(_)) {
                    pairs[at].1 = Node::empty();
                }
                at
            }
            None => {
                pairs.push((key.to_string(), Node::empty()));
                pairs.len() - 1
            }
        };
        &mut pairs[index].1
    }

    pub fn pairs(&self) -> &[(String, Node)] {
        match self {
            Node::Branch(pairs) => pairs,
            Node::Text(_) => &[],
        }
    }
}

pub fn parse(input: &str) -> Result<Node, String> {
    let bytes: Vec<char> = input.chars().collect();
    let mut cursor = 0usize;
    let root = read_pairs(&bytes, &mut cursor, false)?;
    Ok(root)
}

fn skip_trivia(chars: &[char], cursor: &mut usize) {
    loop {
        while *cursor < chars.len() && chars[*cursor].is_whitespace() {
            *cursor += 1;
        }
        if *cursor + 1 < chars.len() && chars[*cursor] == '/' && chars[*cursor + 1] == '/' {
            while *cursor < chars.len() && chars[*cursor] != '\n' {
                *cursor += 1;
            }
            continue;
        }
        break;
    }
}

fn read_word(chars: &[char], cursor: &mut usize) -> Option<String> {
    skip_trivia(chars, cursor);
    if *cursor >= chars.len() {
        return None;
    }
    if chars[*cursor] == '"' {
        *cursor += 1;
        let mut out = String::new();
        while *cursor < chars.len() {
            let c = chars[*cursor];
            *cursor += 1;
            match c {
                '"' => return Some(out),
                '\\' if *cursor < chars.len() => {
                    let escaped = chars[*cursor];
                    *cursor += 1;
                    out.push(match escaped {
                        'n' => '\n',
                        't' => '\t',
                        'r' => '\r',
                        other => other,
                    });
                }
                other => out.push(other),
            }
        }
        return None;
    }
    let start = *cursor;
    while *cursor < chars.len() {
        let c = chars[*cursor];
        if c.is_whitespace() || matches!(c, '{' | '}' | '"') {
            break;
        }
        *cursor += 1;
    }
    if *cursor == start {
        None
    } else {
        Some(chars[start..*cursor].iter().collect())
    }
}

fn read_pairs(chars: &[char], cursor: &mut usize, nested: bool) -> Result<Node, String> {
    let mut pairs: Vec<(String, Node)> = Vec::new();
    loop {
        skip_trivia(chars, cursor);
        if *cursor >= chars.len() {
            if nested {
                return Err("unbalanced braces".into());
            }
            return Ok(Node::Branch(pairs));
        }
        if chars[*cursor] == '}' {
            if !nested {
                return Err("unexpected }".into());
            }
            *cursor += 1;
            return Ok(Node::Branch(pairs));
        }
        if chars[*cursor] == '{' {
            return Err("unexpected {".into());
        }
        let key = read_word(chars, cursor).ok_or("missing key")?;
        skip_trivia(chars, cursor);
        if *cursor >= chars.len() {
            return Err(format!("key {key} has no value"));
        }
        let value = if chars[*cursor] == '{' {
            *cursor += 1;
            read_pairs(chars, cursor, true)?
        } else {
            Node::Text(read_word(chars, cursor).ok_or("missing value")?)
        };
        skip_trivia(chars, cursor);
        if *cursor < chars.len() && chars[*cursor] == '[' {
            while *cursor < chars.len() && chars[*cursor] != ']' {
                *cursor += 1;
            }
            if *cursor < chars.len() {
                *cursor += 1;
            }
        }
        pairs.push((key, value));
    }
}

pub fn render(node: &Node) -> String {
    let mut out = String::new();
    write_pairs(node, 0, &mut out);
    out
}

fn write_pairs(node: &Node, depth: usize, out: &mut String) {
    let pad = "\t".repeat(depth);
    for (key, value) in node.pairs() {
        match value {
            Node::Text(text) => {
                out.push_str(&pad);
                quote(key, out);
                out.push_str("\t\t");
                quote(text, out);
                out.push('\n');
            }
            Node::Branch(_) => {
                out.push_str(&pad);
                quote(key, out);
                out.push_str("\n{\n");
                write_pairs(value, depth + 1, out);
                out.push_str(&pad);
                out.push_str("}\n");
            }
        }
    }
}

fn quote(value: &str, out: &mut String) {
    out.push('"');
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\"users\"\n{\n\t\"76561198000000001\"\n\t{\n\t\t\"AccountName\"\t\t\"old_name\"\n\t\t\"PersonaName\"\t\t\"Old Persona\"\n\t\t\"MostRecent\"\t\t\"1\"\n\t\t\"Timestamp\"\t\t\"1700000000\"\n\t}\n\t\"76561198000000002\"\n\t{\n\t\t\"AccountName\"\t\t\"other\"\n\t\t\"MostRecent\"\t\t\"0\"\n\t}\n}\n";

    #[test]
    fn round_trips_a_loginusers_file() {
        let tree = parse(SAMPLE).unwrap();
        let again = parse(&render(&tree)).unwrap();
        assert_eq!(tree, again);
        assert_eq!(
            tree.get("users")
                .unwrap()
                .get("76561198000000001")
                .unwrap()
                .get("AccountName")
                .unwrap()
                .text(),
            Some("old_name")
        );
    }

    #[test]
    fn handles_escapes_comments_and_conditionals() {
        let tree = parse(
            "\"root\" { // note\n \"a\" \"x\\\"y\\\\z\" [$WIN32]\n \"b\" \"line\\nbreak\"\n}",
        )
        .unwrap();
        assert_eq!(
            tree.get("root").unwrap().get("a").unwrap().text(),
            Some("x\"y\\z")
        );
        assert_eq!(
            tree.get("root").unwrap().get("b").unwrap().text(),
            Some("line\nbreak")
        );
        let rendered = render(&tree);
        assert!(rendered.contains("\\\""));
        assert_eq!(parse(&rendered).unwrap(), tree);
    }

    #[test]
    fn merges_preserve_siblings() {
        let mut tree = parse(SAMPLE).unwrap();
        let users = tree.branch("users");
        let entry = users.branch("76561198000000001");
        entry.set("AccountName", "new_name");
        entry.set("AllowAutoLogin", "1");
        assert_eq!(
            entry.get("PersonaName").unwrap().text(),
            Some("Old Persona")
        );
        assert_eq!(
            users
                .get("76561198000000002")
                .unwrap()
                .get("AccountName")
                .unwrap()
                .text(),
            Some("other")
        );
        assert_eq!(users.pairs().len(), 2);
    }

    #[test]
    fn rejects_broken_files() {
        assert!(parse("\"a\" {").is_err());
        assert!(parse("\"a\" \"b\" }").is_err());
        assert!(parse("\"a\"").is_err());
    }

    #[test]
    fn empty_input_is_an_empty_branch() {
        assert_eq!(parse("").unwrap(), Node::empty());
        assert_eq!(render(&Node::empty()), "");
    }
}
