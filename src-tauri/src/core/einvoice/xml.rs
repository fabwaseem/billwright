// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! A very small XML writer. Empty values are never written, because empty elements
//! are themselves a rule violation (PEPPOL-EN16931-R008).

pub struct Xml {
    out: String,
    open: Vec<&'static str>,
}

/// Escape text and drop characters XML 1.0 cannot carry.
pub fn escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\t' | '\n' => o.push(c),
            '\r' => {}
            c if (c as u32) < 0x20 || c == '\u{fffe}' || c == '\u{ffff}' => {}
            c => o.push(c),
        }
    }
    o
}

impl Xml {
    pub fn new(root: &'static str, namespaces: &[(&str, &str)]) -> Self {
        let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<");
        out.push_str(root);
        for (p, u) in namespaces {
            out.push_str(&format!(" {p}=\"{u}\""));
        }
        out.push('>');
        Self {
            out,
            open: vec![root],
        }
    }

    fn indent(&mut self) {
        self.out.push('\n');
        for _ in 0..self.open.len() {
            self.out.push_str("  ");
        }
    }

    /// Write a group. If its body writes nothing, the group is not written either.
    pub fn group(&mut self, name: &'static str, body: impl FnOnce(&mut Self)) {
        let start = self.out.len();
        self.indent();
        self.out.push_str(&format!("<{name}>"));
        let inner = self.out.len();
        self.open.push(name);
        body(self);
        self.open.pop();
        if self.out.len() == inner {
            self.out.truncate(start);
            return;
        }
        self.indent();
        self.out.push_str(&format!("</{name}>"));
    }

    pub fn empty(&mut self, name: &str) {
        self.indent();
        self.out.push_str(&format!("<{name}/>"));
    }

    pub fn text(&mut self, name: &str, value: &str) {
        self.attr(name, value, &[]);
    }

    pub fn attr(&mut self, name: &str, value: &str, attrs: &[(&str, &str)]) {
        if value.trim().is_empty() {
            return;
        }
        self.indent();
        self.out.push_str(&format!("<{name}"));
        for (k, v) in attrs.iter().filter(|(_, v)| !v.is_empty()) {
            self.out.push_str(&format!(" {k}=\"{}\"", escape(v)));
        }
        self.out.push_str(&format!(">{}</{name}>", escape(value)));
    }

    pub fn opt(&mut self, name: &str, value: &Option<String>) {
        if let Some(v) = value {
            self.text(name, v);
        }
    }

    pub fn finish(mut self) -> String {
        if let Some(root) = self.open.pop() {
            self.out.push_str(&format!("\n</{root}>\n"));
        }
        self.out
    }
}
