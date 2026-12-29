//! The bracketed text KiCad writes.
#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Word(String),
    List(Vec<Node>),
}
impl Node {
    pub fn parse(text: &str) -> Result<Self, String> {
        let (mut stack, mut line): (Vec<Vec<Node>>, _) = (vec![], 1);
        let mut chars = text.chars().peekable();
        let mut done = None;
        while let Some(c) = chars.next() {
            if c == '\n' {
                line += 1;
            }
            if c.is_whitespace() {
                continue;
            }
            if done.is_some() {
                return Err(format!("line {line}: text after the end"));
            }
            let node = match c {
                '(' => {
                    stack.push(vec![]);
                    continue;
                }
                ')' => Self::List(stack.pop().ok_or(format!("line {line}: one bracket too many"))?),
                '"' => {
                    let mut s = String::new();
                    loop {
                        match chars.next().ok_or(format!("line {line}: a quoted text does not end"))? {
                            '"' => break,
                            '\\' => s.extend(chars.next()),
                            c => s.push(c),
                        }
                    }
                    Self::Word(s)
                }
                c => {
                    let mut s = String::from(c);
                    while let Some(c) = chars.next_if(|c| !c.is_whitespace() && !"()\"".contains(*c)) {
                        s.push(c);
                    }
                    Self::Word(s)
                }
            };
            match stack.last_mut() {
                Some(top) => top.push(node),
                None => done = Some(node),
            }
        }
        if stack.is_empty() {
            done.ok_or("the file is empty".into())
        } else {
            Err(format!("{} brackets are not closed", stack.len()))
        }
    }
    pub fn items(&self) -> &[Node] {
        if let Self::List(l) = self { l } else { &[] }
    }
    /// The first word of a list, which says what it is.
    pub fn name(&self) -> &str {
        self.items().first().and_then(Node::word).unwrap_or("")
    }
    pub fn word(&self) -> Option<&str> {
        if let Self::Word(w) = self { Some(w) } else { None }
    }
    pub fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Node> {
        self.items().iter().filter(move |n| n.name() == name)
    }
    pub fn get<'a>(&'a self, name: &'a str) -> Result<&'a Node, String> {
        self.all(name).next().ok_or_else(|| format!("({} ...) has no ({name} ...)", self.name()))
    }
    /// Word number `k` after the name.
    pub fn text(&self, k: usize) -> Result<&str, String> {
        self.items()
            .get(k + 1)
            .and_then(Node::word)
            .ok_or_else(|| format!("({} ...) has no value {}", self.name(), k + 1))
    }
    pub fn number(&self, k: usize) -> Result<f64, String> {
        let t = self.text(k)?;
        t.parse()
            .ok()
            .filter(|v: &f64| v.is_finite())
            .ok_or_else(|| format!("({} ...): '{t}' is not a number", self.name()))
    }
}
