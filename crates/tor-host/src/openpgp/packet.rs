//! Packets, subpackets and multiprecision integers.

use super::*;

pub(super) struct Packet<'a> {
    pub(super) tag: u8,
    pub(super) body: &'a [u8],
}

pub(super) fn packets(data: &[u8]) -> Result<Vec<Packet<'_>>, Error> {
    let mut found = Vec::new();
    let mut at = 0;
    let take = |at: &mut usize, count: usize| -> Result<&[u8], Error> {
        let end = at
            .checked_add(count)
            .filter(|end| *end <= data.len())
            .ok_or(Error::BadPacket("cut short"))?;
        let bytes = &data[*at..end];
        *at = end;
        Ok(bytes)
    };
    while at < data.len() {
        let first = take(&mut at, 1)?[0];
        if first & 0x80 == 0 {
            return Err(Error::BadPacket("not a packet header"));
        }
        let (tag, length) = if first & 0x40 != 0 {
            let tag = first & 0x3F;
            let first_length = take(&mut at, 1)?[0] as usize;
            let length = match first_length {
                0..=191 => first_length,
                192..=223 => {
                    let second = take(&mut at, 1)?[0] as usize;
                    ((first_length - 192) << 8) + second + 192
                }
                255 => {
                    let bytes = take(&mut at, 4)?;
                    u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize
                }
                _ => return Err(Error::Unsupported("a packet of partial length")),
            };
            (tag, length)
        } else {
            let tag = (first >> 2) & 0x0F;
            let length = match first & 3 {
                0 => take(&mut at, 1)?[0] as usize,
                1 => {
                    let bytes = take(&mut at, 2)?;
                    usize::from(u16::from_be_bytes([bytes[0], bytes[1]]))
                }
                2 => {
                    let bytes = take(&mut at, 4)?;
                    u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize
                }
                _ => return Err(Error::Unsupported("a packet of no set length")),
            };
            (tag, length)
        };
        found.push(Packet {
            tag,
            body: take(&mut at, length)?,
        });
    }
    Ok(found)
}

/// A multiprecision integer: its bytes with no leading zero.
pub(super) fn mpi<'a>(data: &mut &'a [u8]) -> Result<&'a [u8], Error> {
    if data.len() < 2 {
        return Err(Error::BadPacket("a number is cut short"));
    }
    let bits = usize::from(u16::from_be_bytes([data[0], data[1]]));
    let length = bits.div_ceil(8);
    if data.len() < 2 + length {
        return Err(Error::BadPacket("a number is cut short"));
    }
    let number = &data[2..2 + length];
    *data = &data[2 + length..];
    let zeros = number.iter().take_while(|byte| **byte == 0).count();
    Ok(&number[zeros..])
}

/// The subpackets of an area: their type (without the critical bit) and data.
pub(super) fn subpackets(mut area: &[u8]) -> Result<Vec<(u8, &[u8])>, Error> {
    let mut found = Vec::new();
    while !area.is_empty() {
        let (length, header): (usize, usize) = match area[0] {
            first @ 0..=191 => (usize::from(first), 1),
            first @ 192..=254 => {
                let second = *area
                    .get(1)
                    .ok_or(Error::BadPacket("a subpacket is cut short"))?;
                (
                    ((usize::from(first) - 192) << 8) + usize::from(second) + 192,
                    2,
                )
            }
            255 => {
                let bytes = area
                    .get(1..5)
                    .ok_or(Error::BadPacket("a subpacket is cut short"))?;
                (
                    u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize,
                    5,
                )
            }
        };
        let end = header
            .checked_add(length)
            .filter(|end| *end <= area.len() && length > 0)
            .ok_or(Error::BadPacket("a subpacket is cut short"))?;
        found.push((area[header] & 0x7F, &area[header + 1..end]));
        area = &area[end..];
    }
    Ok(found)
}

pub(super) fn be32(data: &[u8]) -> Option<u32> {
    (data.len() == 4).then(|| u32::from_be_bytes([data[0], data[1], data[2], data[3]]))
}
