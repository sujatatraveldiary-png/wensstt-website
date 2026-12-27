use std::collections::BTreeMap;
use std::fmt;

/// A block with its properties, e.g. `minecraft:oak_stairs[facing=east,half=bottom]`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BlockState {
    pub name: String,
    pub properties: BTreeMap<String, String>,
}

impl BlockState {
    pub fn new(name: &str, properties: BTreeMap<String, String>) -> Self {
        let name = if name.contains(':') { name.to_string() } else { format!("minecraft:{name}") };
        BlockState { name, properties }
    }

    pub fn air() -> Self {
        BlockState { name: "minecraft:air".into(), properties: BTreeMap::new() }
    }

    /// Name without the "minecraft:" part.
    pub fn path(&self) -> &str {
        match self.name.find(':') {
            Some(i) => &self.name[i + 1..],
            None => &self.name,
        }
    }

    pub fn get(&self, property: &str) -> Option<&str> {
        self.properties.get(property).map(String::as_str)
    }

    pub fn is_air(&self) -> bool {
        matches!(self.path(), "air" | "cave_air" | "void_air")
    }
}

impl fmt::Display for BlockState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)?;
        if self.properties.is_empty() {
            return Ok(());
        }
        f.write_str("[")?;
        for (i, (k, v)) in self.properties.iter().enumerate() {
            if i > 0 {
                f.write_str(",")?;
            }
            write!(f, "{k}={v}")?;
        }
        f.write_str("]")
    }
}
