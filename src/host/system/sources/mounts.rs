use std::path::PathBuf;

const APART: &str = " - ";

pub struct Mount {
    pub number: String,
    pub point: PathBuf,
    pub source: String,
}

pub fn mounts(info: &str) -> Vec<Mount> {
    info.lines().filter_map(mount).collect()
}

fn mount(line: &str) -> Option<Mount> {
    let (place, origin) = line.split_once(APART)?;
    let mut place = place.split(' ').skip(2);
    let (number, point) = (place.next()?, place.nth(1)?);
    Some(Mount {
        number: number.to_owned(),
        point: plain(point).into(),
        source: plain(origin.split(' ').nth(1)?),
    })
}

fn plain(escaped: &str) -> String {
    let mut parts = escaped.split('\\');
    let mut text = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let code = part
            .get(..3)
            .and_then(|code| u8::from_str_radix(code, 8).ok());
        match code.filter(u8::is_ascii) {
            Some(code) => {
                text.push(code.into());
                text.push_str(&part[3..]);
            }
            None => {
                text.push('\\');
                text.push_str(part);
            }
        }
    }
    text
}
