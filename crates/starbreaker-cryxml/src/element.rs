//! An owned XML element tree: a [`CryXml`] document that can be changed, and written back as CryXmlB for the code that
//! reads documents through [`CryXml`].
use crate::cryxml::{CryXml, MAGIC};
use crate::types::CryXmlNode;
use std::collections::HashMap;

/// One element with its attributes in file order, its text and its child elements.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Element {
    pub tag: String,
    pub content: String,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<Element>,
}

impl From<&CryXml<'_>> for Element {
    fn from(xml: &CryXml<'_>) -> Self {
        fn element(xml: &CryXml<'_>, node: &CryXmlNode) -> Element {
            Element {
                tag: xml.node_tag(node).to_owned(),
                content: xml.node_content(node).to_owned(),
                attributes: xml.node_attributes(node).map(|(k, v)| (k.to_owned(), v.to_owned())).collect(),
                children: xml.node_children(node).map(|child| element(xml, child)).collect(),
            }
        }
        element(xml, xml.root())
    }
}

impl Element {
    /// The value of an attribute, its name in any case.
    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    /// Sets an attribute: the one of that name (in any case) when there is one, else a new one at the end.
    pub fn set_attribute(&mut self, name: &str, value: &str) {
        match self.attributes.iter_mut().find(|(k, _)| k.eq_ignore_ascii_case(name)) {
            Some((_, old)) => value.clone_into(old),
            None => self.attributes.push((name.to_owned(), value.to_owned())),
        }
    }

    /// The first child element of that tag.
    pub fn child(&self, tag: &str) -> Option<&Element> {
        self.children.iter().find(|child| child.tag == tag)
    }

    /// This element and everything below it, in document order.
    pub fn descendants(&self) -> impl Iterator<Item = &Element> {
        let mut open = vec![self];
        std::iter::from_fn(move || {
            let next = open.pop()?;
            open.extend(next.children.iter().rev());
            Some(next)
        })
    }

    /// The document as CryXmlB, for [`crate::from_bytes`]. An element of more than 65,535 attributes or children has no
    /// such form (the counts are 16 bits wide); a document that was read from one never has.
    pub fn to_cryxmlb(&self) -> Vec<u8> {
        #[derive(Default)]
        struct Tables {
            nodes: Vec<[u8; 28]>,
            attributes: Vec<u8>,
            children: Vec<u8>,
            strings: Vec<u8>,
            offsets: HashMap<String, u32>,
        }
        impl Tables {
            fn string(&mut self, text: &str) -> u32 {
                if let Some(&offset) = self.offsets.get(text) {
                    return offset;
                }
                let offset = self.strings.len() as u32;
                self.strings.extend(text.as_bytes());
                self.strings.push(0);
                self.offsets.insert(text.to_owned(), offset);
                offset
            }

            fn add(&mut self, element: &Element, parent: i32) -> i32 {
                let index = self.nodes.len();
                self.nodes.push([0; 28]);
                let first_attribute = (self.attributes.len() / 8) as i32;
                for (key, value) in &element.attributes {
                    let (key, value) = (self.string(key), self.string(value));
                    self.attributes.extend(key.to_le_bytes());
                    self.attributes.extend(value.to_le_bytes());
                }
                let children: Vec<i32> = element.children.iter().map(|child| self.add(child, index as i32)).collect();
                let first_child = (self.children.len() / 4) as i32;
                self.children.extend(children.iter().flat_map(|child| child.to_le_bytes()));
                let (tag, content) = (self.string(&element.tag), self.string(&element.content));
                let count = |n: usize| u16::try_from(n).expect("a CryXmlB element has at most 65,535 attributes or children");
                let mut node = Vec::with_capacity(28);
                node.extend(tag.to_le_bytes());
                node.extend(content.to_le_bytes());
                node.extend(count(element.attributes.len()).to_le_bytes());
                node.extend(count(element.children.len()).to_le_bytes());
                for value in [parent, first_attribute, first_child, 0] {
                    node.extend(value.to_le_bytes());
                }
                self.nodes[index].copy_from_slice(&node);
                index as i32
            }
        }
        let mut tables = Tables::default();
        tables.add(self, -1);
        // The header: the file's size, then position and count (or size) of the node, attribute, child and string tables.
        const HEADER: usize = MAGIC.len() + 9 * 4;
        let nodes = tables.nodes.concat();
        let children_at = HEADER + nodes.len();
        let attributes_at = children_at + tables.children.len();
        let strings_at = attributes_at + tables.attributes.len();
        let mut out = MAGIC.to_vec();
        for value in [
            strings_at + tables.strings.len(),
            HEADER,
            tables.nodes.len(),
            attributes_at,
            tables.attributes.len() / 8,
            children_at,
            tables.children.len() / 4,
            strings_at,
            tables.strings.len(),
        ] {
            out.extend((value as u32).to_le_bytes());
        }
        for table in [&nodes, &tables.children, &tables.attributes, &tables.strings] {
            out.extend(table);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn element(tag: &str, attributes: &[(&str, &str)], children: Vec<Element>) -> Element {
        let attributes = attributes.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect();
        Element { tag: tag.to_owned(), content: String::new(), attributes, children }
    }

    #[test]
    fn a_tree_written_as_cryxmlb_reads_back() {
        let mut root = element(
            "Vehicle",
            &[("name", "A"), ("empty", "")],
            vec![
                element("Parts", &[], vec![element("Part", &[("name", "A"), ("mass", "1")], vec![]), element("Part", &[("name", "B")], vec![])]),
                element("Text", &[], vec![]),
            ],
        );
        root.children[1].content = "some text".into();
        let bytes = root.to_cryxmlb();
        let xml = crate::from_bytes(&bytes).unwrap();
        assert_eq!(Element::from(&xml), root);
        assert_eq!(root.descendants().map(|e| e.tag.as_str()).collect::<Vec<_>>(), ["Vehicle", "Parts", "Part", "Part", "Text"]);
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize, bytes.len());
    }

    #[test]
    fn attributes_are_found_and_set_in_any_case() {
        let mut part = element("Part", &[("minSize", "2")], vec![]);
        part.set_attribute("minsize", "1");
        part.set_attribute("flags", "left");
        assert_eq!(part.attributes, [("minSize".to_owned(), "1".to_owned()), ("flags".to_owned(), "left".to_owned())]);
        assert_eq!(part.attribute("MINSIZE"), Some("1"));
    }
}
