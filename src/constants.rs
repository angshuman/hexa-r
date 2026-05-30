pub const LINK_DELIMITER: &str = "#";
pub const PATH_DELIMITER: &str = "/";
pub const ANY_PATH: &str = "*";
pub const ID: &str = "id";
pub const DEFAULT_PAGE_SIZE: usize = 25;

pub const GRAPH_DATA: &str = "0"; // numeric like C# GraphType.Data
pub const GRAPH_META: &str = "1";
pub const GRAPH_INFER: &str = "2";

// RDFS / meta constants used by reasoner (from original C# Constants)
pub const INVERSE_OF: &str = "inverseOf";
pub const DOMAIN: &str = "domain";
pub const RANGE: &str = "range";
pub const SUB_CLASS_OF: &str = "subClassOf";
pub const SUB_PROPERTY_OF: &str = "subPropertyOf";
pub const TYPE: &str = "type";
