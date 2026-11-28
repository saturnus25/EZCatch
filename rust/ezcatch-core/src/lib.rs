use std::io::Read;

pub mod dictionary;
pub mod dictionary_store;
pub mod scan;

pub(crate) fn bounded_read(
    mut reader: impl std::io::Read,
    limit: usize,
) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    std::io::Read::take(&mut reader, limit as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "límite de bytes excedido",
        ));
    }
    Ok(bytes)
}
