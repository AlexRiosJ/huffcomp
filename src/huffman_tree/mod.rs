use serde::{Deserialize, Serialize};
use std::collections::{BinaryHeap, HashMap};

pub mod node;
use node::Node;
use node::NodeType::{Character, Joint};

#[derive(Serialize, Deserialize)]
pub struct HuffmanTree {
    root: Node,
}

impl HuffmanTree {
    pub fn new(freq_map: &HashMap<u32, u32>) -> HuffmanTree {
        let mut queue = BinaryHeap::new();

        for (ch, freq) in freq_map {
            let new_node = Node::new(Character(*ch as u32), *freq);
            queue.push(new_node);
        }

        let mut left_node: Node;
        let mut right_node: Node;
        let mut joint_node: Node;

        while queue.len() >= 2 {
            left_node = queue.pop().unwrap();
            right_node = queue.pop().unwrap();

            joint_node = Node::new(Joint, left_node.frequency + right_node.frequency);
            joint_node.left = Some(Box::new(left_node));
            joint_node.right = Some(Box::new(right_node));

            queue.push(joint_node);
        }

        let root = queue.pop().unwrap();

        // Degenerate case: the input has a single distinct symbol, so the merge
        // loop above never ran and `root` is a bare `Character` leaf. A leaf root
        // would be assigned a zero-length code, which drops all data on
        // compression and yields an empty file on decompression. Wrap the lone
        // symbol in a `Joint` root with duplicated children so it gets a 1-bit
        // code and the generic compress/decompress traversal round-trips.
        let root = if let Character(_) = root.value {
            let mut joint = Node::new(Joint, root.frequency);
            joint.left = Some(Box::new(root.clone()));
            joint.right = Some(Box::new(root));
            joint
        } else {
            root
        };

        HuffmanTree { root }
    }

    pub fn _print(&self) {
        println!("-------------Printing Tree--------------");
        self._print_recursive(&self.root, 0);
        println!("----------------------------------------");
    }

    fn _print_recursive(&self, node: &Node, spaces: u32) {
        let mut temp = String::from("");
        for _ in 0..spaces {
            temp.push_str("|  ");
        }
        println!("{}{}", temp, node);

        if let (Some(left), Some(right)) = (&node.left, &node.right) {
            self._print_recursive(&*left, spaces + 1);
            self._print_recursive(&*right, spaces + 1);
        }
    }

    pub fn get_root(&self) -> &Node {
        &self.root
    }
}

pub fn fill_code_table(code_table: &mut HashMap<u32, (u64, u8)>, tree: &HuffmanTree) {
    fill_code_table_recursive(code_table, &tree.get_root(), 0, 0).unwrap();
}

fn fill_code_table_recursive<'a>(
    code_table: &'a mut HashMap<u32, (u64, u8)>,
    node: &Node,
    bits: u64,
    len: u8,
) -> Result<(), &'static str> {
    if let None = &node.left {
        let character: u32;
        if let Character(c) = &node.value {
            character = *c;
        } else {
            return Err("Something went wrong with the table creation");
        }
        code_table.insert(character, (bits, len));
        return Ok(());
    }

    if len >= 64 {
        return Err("Huffman code length exceeds 64 bits");
    }

    Ok(
        if let (Some(left), Some(right)) = (&node.left, &node.right) {
            fill_code_table_recursive(code_table, &*left, bits << 1, len + 1)?;
            fill_code_table_recursive(code_table, &*right, (bits << 1) | 1, len + 1)?;
        },
    )
}

pub fn char_freq(contents: &String) -> HashMap<u32, u32> {
    let mut freq_map: HashMap<u32, u32> = HashMap::new();

    for c in contents.chars() {
        let count = freq_map.entry(c as u32).or_insert(0);
        *count += 1;
    }

    freq_map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn char_freq_counts_ascii() {
        let freq = char_freq(&String::from("aaab c"));
        assert_eq!(freq[&('a' as u32)], 3);
        assert_eq!(freq[&('b' as u32)], 1);
        assert_eq!(freq[&(' ' as u32)], 1);
        assert_eq!(freq[&('c' as u32)], 1);
        // 4 distinct symbols: a, b, space, c
        assert_eq!(freq.len(), 4);
    }

    #[test]
    fn char_freq_counts_multibyte_and_control_chars() {
        // "é" and "😀" are multi-byte in UTF-8 but single `char`s here.
        let freq = char_freq(&String::from("é😀\n\r\0\néé"));
        assert_eq!(freq[&('é' as u32)], 3);
        assert_eq!(freq[&('😀' as u32)], 1);
        assert_eq!(freq[&('\n' as u32)], 2);
        assert_eq!(freq[&('\r' as u32)], 1);
        assert_eq!(freq[&('\0' as u32)], 1);
        assert_eq!(freq.len(), 5);
    }

    #[test]
    fn huffman_tree_produces_optimal_code_lengths() {
        // Classic distribution a:5, b:2, c:1, d:1.
        // The optimal Huffman code-length multiset is {1, 2, 3, 3},
        // regardless of heap tie-breaking.
        let mut freq_map: HashMap<u32, u32> = HashMap::new();
        for &(ch, freq) in [('a', 5u32), ('b', 2), ('c', 1), ('d', 1)].iter() {
            freq_map.insert(ch as u32, freq);
        }
        let tree = HuffmanTree::new(&freq_map);

        let mut code_table: HashMap<u32, (u64, u8)> = HashMap::new();
        fill_code_table(&mut code_table, &tree);

        let mut lengths: Vec<u8> = code_table.values().map(|&(_, len)| len).collect();
        lengths.sort_unstable();
        assert_eq!(lengths, vec![1, 2, 3, 3]);

        // Weighted path length (total encoded bits) must be optimal: 15.
        let total_bits: u32 = code_table
            .iter()
            .map(|(sym, &(_, len))| freq_map[sym] * len as u32)
            .sum();
        assert_eq!(total_bits, 15);
    }

    fn is_prefix(a: (u64, u8), b: (u64, u8)) -> bool {
        // Is code `a` a prefix of code `b`?
        let (abits, alen) = a;
        let (bbits, blen) = b;
        alen <= blen && (bbits >> (blen - alen)) == abits
    }

    #[test]
    fn fill_code_table_is_prefix_free() {
        let mut freq_map: HashMap<u32, u32> = HashMap::new();
        for &(ch, freq) in [('a', 7u32), ('b', 5), ('c', 3), ('d', 2), ('e', 1)].iter() {
            freq_map.insert(ch as u32, freq);
        }
        let tree = HuffmanTree::new(&freq_map);

        let mut code_table: HashMap<u32, (u64, u8)> = HashMap::new();
        fill_code_table(&mut code_table, &tree);

        assert_eq!(code_table.len(), 5);
        for (_, &(_, len)) in code_table.iter() {
            assert!(len > 0, "multi-symbol codes must be non-empty");
        }

        let codes: Vec<(u64, u8)> = code_table.values().cloned().collect();
        for i in 0..codes.len() {
            for j in 0..codes.len() {
                if i != j {
                    assert!(!is_prefix(codes[i], codes[j]), "codes must be prefix-free");
                }
            }
        }
    }

    #[test]
    fn single_symbol_tree_has_joint_root_with_two_children() {
        let mut freq_map: HashMap<u32, u32> = HashMap::new();
        freq_map.insert('a' as u32, 4);

        let tree = HuffmanTree::new(&freq_map);
        let root = tree.get_root();

        assert_eq!(root.value, Joint);
        assert!(root.left.is_some());
        assert!(root.right.is_some());
    }

    #[test]
    fn single_symbol_gets_positive_length_code() {
        let mut freq_map: HashMap<u32, u32> = HashMap::new();
        freq_map.insert('z' as u32, 7);

        let tree = HuffmanTree::new(&freq_map);
        let mut code_table: HashMap<u32, (u64, u8)> = HashMap::new();
        fill_code_table(&mut code_table, &tree);

        assert_eq!(code_table.len(), 1);
        let (_, len) = code_table[&('z' as u32)];
        assert!(len >= 1, "single symbol must have a non-empty code");
    }

    #[test]
    fn single_symbol_tree_decodes_back_to_the_symbol() {
        let mut freq_map: HashMap<u32, u32> = HashMap::new();
        freq_map.insert('a' as u32, 4);
        let tree = HuffmanTree::new(&freq_map);

        let mut code_table: HashMap<u32, (u64, u8)> = HashMap::new();
        fill_code_table(&mut code_table, &tree);
        let (bits, len) = code_table[&('a' as u32)];

        // Walk the tree following the symbol's code and confirm we land on it.
        let mut node = tree.get_root();
        for i in (0..len).rev() {
            let bit = (bits >> i) & 1;
            let (left, right) = (node.left.as_ref().unwrap(), node.right.as_ref().unwrap());
            node = if bit == 1 { right } else { left };
        }
        assert!(node.left.is_none());
        assert_eq!(node.value, Character('a' as u32));
    }
}
