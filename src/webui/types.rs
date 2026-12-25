use serde::Deserialize;

#[derive(Deserialize)]
pub enum Direction {
    #[serde(rename = "prev")]
    Prev,
    #[serde(rename = "next")]
    Next,
}

#[derive(Deserialize)]
pub struct Cursor {
    pub id: i64,
    pub direction: Direction,
}
