use cortex_syntax::source::SourceId;

use crate::parser::{Parse, parse as parse_text};

#[salsa::db]
pub trait Db: salsa::Database {}

#[salsa::db]
#[derive(Default, Clone)]
pub struct SyntaxDb {
    storage: salsa::Storage<Self>,
}

#[salsa::db]
impl salsa::Database for SyntaxDb {}

#[salsa::db]
impl Db for SyntaxDb {}

#[salsa::input]
pub struct SourceText {
    pub source_id: SourceId,
    #[returns(ref)]
    pub text: String,
}

#[salsa::tracked]
pub fn parse(db: &dyn Db, source: SourceText) -> Parse {
    parse_text(source.text(db), *source.source_id(db))
}
