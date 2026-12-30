use crate::{clt::CltLaminate, cutout::*, raw::*, spring_in::*};
pub fn cutout(_: &CltLaminate, _: &CutoutInput) -> Result<Vec<Quantity>, String> { Ok(vec![]) }
pub fn spring_in(_: &CltLaminate, _: &SpringInInput) -> Result<Vec<Quantity>, String> { Ok(vec![]) }
