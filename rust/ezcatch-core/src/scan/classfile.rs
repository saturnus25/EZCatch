// Reads only the structure needed to associate a JavaFML @Mod declaration with
// its own class file. Constant pool references alone are not annotations.
pub(super) fn mod_entrypoint(bytes: &[u8], class: &str, ids: &[&str]) -> Option<bool> {
    let mut input = Input(bytes);
    if input.take(4)? != [0xca, 0xfe, 0xba, 0xbe] {
        return None;
    }
    input.take(4)?; // Class version.
    let count = usize::from(input.u16()?);
    if !(2..=16_384).contains(&count) {
        return None;
    }
    let mut pool = vec![Constant::Other; count];
    let mut index = 1;
    while index < count {
        let constant = match input.u8()? {
            1 => {
                let size = usize::from(input.u16()?);
                Constant::Utf8(input.take(size)?)
            }
            7 => Constant::Class(input.u16()?),
            3 | 4 | 9..=12 | 17 | 18 => {
                input.take(4)?;
                Constant::Other
            }
            5 | 6 => {
                input.take(8)?;
                index += 2; // Long and double occupy two slots.
                if index > count {
                    return None;
                }
                continue;
            }
            8 | 16 | 19 | 20 => {
                input.take(2)?;
                Constant::Other
            }
            15 => {
                input.take(3)?;
                Constant::Other
            }
            _ => return None,
        };
        pool[index] = constant;
        index += 1;
    }
    input.take(2)?; // Access flags.
    let Constant::Class(name) = *pool.get(usize::from(input.u16()?))? else {
        return None;
    };
    if utf8(&pool, name)? != class.replace('.', "/").as_bytes() {
        return None;
    }
    input.take(2)?; // Superclass.
    let interfaces = usize::from(input.u16()?);
    input.take(interfaces * 2)?;
    for _ in 0..2 {
        // Fields and methods.
        for _ in 0..input.u16()? {
            input.take(6)?;
            for _ in 0..input.u16()? {
                attribute(&mut input)?;
            }
        }
    }
    let mut matched = false;
    for _ in 0..input.u16()? {
        let (name, mut attribute) = attribute(&mut input)?;
        if utf8(&pool, name)? == b"RuntimeVisibleAnnotations" {
            for _ in 0..attribute.u16()? {
                matched |= annotation(&mut attribute, &pool, ids, 0)?;
            }
            if !attribute.0.is_empty() {
                return None;
            }
        }
    }
    input.0.is_empty().then_some(matched)
}

#[derive(Clone, Copy)]
enum Constant<'a> {
    Other,
    Utf8(&'a [u8]),
    Class(u16),
}

fn utf8<'a>(pool: &[Constant<'a>], index: u16) -> Option<&'a [u8]> {
    match pool.get(usize::from(index))? {
        Constant::Utf8(bytes) => Some(bytes),
        _ => None,
    }
}

fn attribute<'a>(input: &mut Input<'a>) -> Option<(u16, Input<'a>)> {
    let name = input.u16()?;
    let size = input.u32()? as usize;
    Some((name, Input(input.take(size)?)))
}

fn annotation(
    input: &mut Input<'_>,
    pool: &[Constant<'_>],
    ids: &[&str],
    depth: usize,
) -> Option<bool> {
    let kind = utf8(pool, input.u16()?)?;
    let is_mod = depth == 0
        && matches!(
            kind,
            b"Lcpw/mods/fml/common/Mod;"
                | b"Lnet/minecraftforge/fml/common/Mod;"
                | b"Lnet/neoforged/fml/common/Mod;"
        );
    let mut matched = false;
    for _ in 0..input.u16()? {
        let name = utf8(pool, input.u16()?)?;
        let value = element(input, pool, depth + 1)?;
        matched |= is_mod
            && matches!(name, b"value" | b"modid")
            && value.is_some_and(|value| ids.iter().any(|id| id.as_bytes() == value));
    }
    Some(matched)
}

fn element<'a>(
    input: &mut Input<'_>,
    pool: &[Constant<'a>],
    depth: usize,
) -> Option<Option<&'a [u8]>> {
    if depth > 8 {
        return None;
    }
    match input.u8()? {
        b's' => return Some(Some(utf8(pool, input.u16()?)?)),
        b'B' | b'C' | b'D' | b'F' | b'I' | b'J' | b'S' | b'Z' | b'c' => {
            input.take(2)?;
        }
        b'e' => {
            input.take(4)?;
        }
        b'@' => {
            annotation(input, pool, &[], depth)?;
        }
        b'[' => {
            for _ in 0..input.u16()? {
                element(input, pool, depth + 1)?;
            }
        }
        _ => return None,
    }
    Some(None)
}

struct Input<'a>(&'a [u8]);

impl<'a> Input<'a> {
    fn take(&mut self, len: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(len)?;
        self.0 = rest;
        Some(taken)
    }

    fn u8(&mut self) -> Option<u8> {
        Some(*self.take(1)?.first()?)
    }

    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_be_bytes(self.take(2)?.try_into().ok()?))
    }

    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_be_bytes(self.take(4)?.try_into().ok()?))
    }
}

#[cfg(test)]
mod tests {
    use super::mod_entrypoint;

    #[test]
    fn javafml_annotation_requires_own_name_and_a_mod_id_from_the_descriptor() {
        // Minimal class structure with one class-level RuntimeVisibleAnnotations attribute.
        let mut class = vec![0xca, 0xfe, 0xba, 0xbe, 0, 0, 0, 65, 0, 9];
        for text in [
            "fixture/example/Mod",
            "java/lang/Object",
            "RuntimeVisibleAnnotations",
            "Lnet/neoforged/fml/common/Mod;",
            "value",
            "fixture",
        ] {
            class.push(1);
            class.extend((text.len() as u16).to_be_bytes());
            class.extend(text.as_bytes());
        }
        class.extend([7, 0, 1, 7, 0, 2]); // Class and superclass.
        class.extend([0, 0x21, 0, 7, 0, 8, 0, 0, 0, 0, 0, 0, 0, 1]);
        class.extend([0, 3, 0, 0, 0, 11, 0, 1, 0, 4, 0, 1, 0, 5, b's', 0, 6]);
        assert_eq!(
            mod_entrypoint(&class, "fixture.example.Mod", &["fixture"]),
            Some(true)
        );
        assert_eq!(
            mod_entrypoint(&class, "fixture.example.Mod", &["other"]),
            Some(false)
        );
        assert_eq!(
            mod_entrypoint(&class, "fixture.example.Other", &["fixture"]),
            None
        );
        for length in 0..class.len() {
            assert_ne!(
                mod_entrypoint(&class[..length], "fixture.example.Mod", &["fixture"]),
                Some(true)
            );
        }
        class.truncate(class.len() - 17);
        let count = class.len() - 1;
        class[count] = 0;
        assert_eq!(
            mod_entrypoint(&class, "fixture.example.Mod", &["fixture"]),
            Some(false)
        );
    }
}
