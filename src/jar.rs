//! The steps a jar implements, read from its class files.
//!
//! A dependency of a project comes as a jar: compiled classes, no sources. Gauge's Java
//! runner finds the steps in them by the `@Step` annotation of the methods, and so does
//! this: the annotation holds the step exactly as its author wrote it, with the names of
//! the parameters, and the class file says which source file and line the method is from.

use serde::{Deserialize, Serialize};

/// The annotation of a step implementation, as a class file names it.
const STEP: &str = "Lcom/thoughtworks/gauge/Step;";

/// A method of a class in a jar that implements steps.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Method {
    /// The steps as written in the annotation: more than one when it has aliases.
    pub texts: Vec<String>,
    /// `com.acme.steps.SharedSteps`.
    pub class: String,
    /// `open`.
    pub name: String,
    /// The source file of the class, by its package: `com/acme/steps/SharedSteps.java`.
    /// Empty when the class was compiled without that.
    pub source: String,
    /// The first line of the method's code (1-based), 0 when not known.
    pub line: u32,
}

/// Reads big-endian numbers off a class file; past its end everything is 0 and `ok` is false.
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
    ok: bool,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0, ok: true }
    }

    fn take(&mut self, len: usize) -> &'a [u8] {
        match self.at.checked_add(len).and_then(|end| self.bytes.get(self.at..end)) {
            Some(slice) => {
                self.at += len;
                slice
            }
            None => {
                self.ok = false;
                self.at = self.bytes.len();
                &[]
            }
        }
    }

    fn u8(&mut self) -> u8 {
        self.take(1).first().copied().unwrap_or(0)
    }

    fn u16(&mut self) -> u16 {
        let b = self.take(2);
        if b.len() == 2 { u16::from_be_bytes([b[0], b[1]]) } else { 0 }
    }

    fn u32(&mut self) -> u32 {
        let b = self.take(4);
        if b.len() == 4 { u32::from_be_bytes([b[0], b[1], b[2], b[3]]) } else { 0 }
    }
}

/// The constant pool of a class: its texts, and the names of its classes.
struct Pool<'a> {
    utf8: Vec<Option<&'a [u8]>>,
    class: Vec<u16>,
}

impl Pool<'_> {
    fn text(&self, index: u16) -> String {
        let bytes = self.utf8.get(index as usize).copied().flatten().unwrap_or_default();
        String::from_utf8_lossy(bytes).into_owned()
    }

    fn is(&self, index: u16, text: &str) -> bool {
        self.utf8.get(index as usize).copied().flatten() == Some(text.as_bytes())
    }
}

fn pool<'a>(r: &mut Reader<'a>) -> Pool<'a> {
    let count = r.u16() as usize;
    let mut pool = Pool { utf8: vec![None; count.max(1)], class: vec![0; count.max(1)] };
    let mut index = 1;
    while index < count && r.ok {
        match r.u8() {
            1 => {
                let len = r.u16() as usize;
                pool.utf8[index] = Some(r.take(len));
            }
            7 => pool.class[index] = r.u16(),
            8 | 16 | 19 | 20 => drop(r.take(2)),
            3 | 4 | 9 | 10 | 11 | 12 | 17 | 18 => drop(r.take(4)),
            // A long or a double takes two places.
            5 | 6 => {
                r.take(8);
                index += 1;
            }
            15 => drop(r.take(3)),
            _ => r.ok = false,
        }
        index += 1;
    }
    pool
}

/// Skips the value of an annotation's element, or returns its texts when it is a text or a
/// list of texts.
fn element(r: &mut Reader, pool: &Pool, depth: u32) -> Vec<String> {
    if depth > 8 {
        r.ok = false;
        return Vec::new();
    }
    match r.u8() {
        b's' => vec![pool.text(r.u16())],
        b'B' | b'C' | b'D' | b'F' | b'I' | b'J' | b'S' | b'Z' | b'c' => {
            r.take(2);
            Vec::new()
        }
        b'e' => {
            r.take(4);
            Vec::new()
        }
        b'@' => {
            annotation(r, pool, depth + 1);
            Vec::new()
        }
        b'[' => {
            let count = r.u16();
            let mut texts = Vec::new();
            for _ in 0..count {
                if !r.ok {
                    break;
                }
                texts.extend(element(r, pool, depth + 1));
            }
            texts
        }
        _ => {
            r.ok = false;
            Vec::new()
        }
    }
}

/// Reads one annotation; the steps it names when it is `@Step`.
fn annotation(r: &mut Reader, pool: &Pool, depth: u32) -> Option<Vec<String>> {
    let step = pool.is(r.u16(), STEP);
    let mut texts = None;
    for _ in 0..r.u16() {
        if !r.ok {
            break;
        }
        let value = pool.is(r.u16(), "value");
        let found = element(r, pool, depth);
        if step && value {
            texts = Some(found);
        }
    }
    texts.filter(|_| step)
}

/// The first line of the code of a method, from its `Code` attribute.
fn first_line(code: &[u8], pool: &Pool) -> u32 {
    let mut r = Reader::new(code);
    r.take(4);
    let len = r.u32() as usize;
    r.take(len);
    let handlers = r.u16() as usize;
    r.take(handlers * 8);
    let mut first = 0;
    for _ in 0..r.u16() {
        let name = r.u16();
        let len = r.u32() as usize;
        let body = r.take(len);
        if !r.ok {
            break;
        }
        if pool.is(name, "LineNumberTable") {
            let mut lines = Reader::new(body);
            for _ in 0..lines.u16() {
                lines.take(2);
                let line = u32::from(lines.u16());
                if lines.ok && (first == 0 || line < first) {
                    first = line;
                }
            }
        }
    }
    first
}

/// The methods of a class file that implement steps.
pub fn class_steps(bytes: &[u8]) -> Vec<Method> {
    // A class without the annotation's name has no step: most classes of most jars.
    if !bytes.windows(STEP.len()).any(|w| w == STEP.as_bytes()) {
        return Vec::new();
    }
    let mut r = Reader::new(bytes);
    if r.u32() != 0xCAFE_BABE {
        return Vec::new();
    }
    r.take(4);
    let pool = pool(&mut r);
    r.take(2);
    let this = r.u16();
    let internal = pool.text(pool.class.get(this as usize).copied().unwrap_or(0));
    r.take(2);
    let interfaces = r.u16() as usize;
    r.take(interfaces * 2);
    let mut methods = Vec::new();
    // Fields first, then methods: the same shape.
    for is_method in [false, true] {
        for _ in 0..r.u16() {
            r.take(2);
            let name = r.u16();
            r.take(2);
            let (mut texts, mut line) = (None, 0);
            for _ in 0..r.u16() {
                let attribute = r.u16();
                let len = r.u32() as usize;
                let body = r.take(len);
                if !r.ok || !is_method {
                    continue;
                }
                if pool.is(attribute, "RuntimeVisibleAnnotations") {
                    let mut annotations = Reader::new(body);
                    for _ in 0..annotations.u16() {
                        if let Some(found) = annotation(&mut annotations, &pool, 0) {
                            texts = Some(found);
                        }
                        if !annotations.ok {
                            break;
                        }
                    }
                } else if pool.is(attribute, "Code") {
                    line = first_line(body, &pool);
                }
            }
            if let Some(texts) = texts.filter(|t| !t.is_empty() && r.ok) {
                methods.push(Method {
                    texts,
                    class: internal.replace('/', "."),
                    name: pool.text(name),
                    source: String::new(),
                    line,
                });
            }
        }
    }
    if methods.is_empty() || !r.ok {
        return methods;
    }
    // The source file is named without its folder: it is the folder of the class.
    let mut source = String::new();
    for _ in 0..r.u16() {
        let attribute = r.u16();
        let len = r.u32() as usize;
        let body = r.take(len);
        if r.ok && pool.is(attribute, "SourceFile") && body.len() == 2 {
            let file = pool.text(u16::from_be_bytes([body[0], body[1]]));
            source = match internal.rfind('/') {
                Some(slash) => format!("{}/{file}", &internal[..slash]),
                None => file,
            };
        }
    }
    for method in &mut methods {
        method.source.clone_from(&source);
    }
    methods
}

fn le16(bytes: &[u8], at: usize) -> Option<usize> {
    bytes.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize)
}

fn le32(bytes: &[u8], at: usize) -> Option<usize> {
    bytes.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
}

/// The files of a zip archive: name, and the bytes when asked for.
struct Entry<'a> {
    name: &'a [u8],
    method: usize,
    packed: usize,
    size: usize,
    header: usize,
}

fn entries(zip: &[u8]) -> Vec<Entry<'_>> {
    // The end record is the last thing in the file, before a comment of at most 64 KiB.
    let Some(last) = zip.len().checked_sub(22) else { return Vec::new() };
    let floor = last.saturating_sub(0xFFFF);
    let Some(end) = (floor..=last).rev().find(|&at| zip[at..at + 4] == [0x50, 0x4B, 0x05, 0x06]) else {
        return Vec::new();
    };
    let (Some(count), Some(mut at)) = (le16(zip, end + 10), le32(zip, end + 16)) else { return Vec::new() };
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        if zip.get(at..at + 4) != Some(&[0x50, 0x4B, 0x01, 0x02]) {
            break;
        }
        let read = (|| {
            let (method, packed, size) = (le16(zip, at + 10)?, le32(zip, at + 20)?, le32(zip, at + 24)?);
            let (name, extra, comment) = (le16(zip, at + 28)?, le16(zip, at + 30)?, le16(zip, at + 32)?);
            let header = le32(zip, at + 42)?;
            Some((
                Entry { name: zip.get(at + 46..at + 46 + name)?, method, packed, size, header },
                46 + name + extra + comment,
            ))
        })();
        let Some((entry, len)) = read else { break };
        out.push(entry);
        at += len;
    }
    out
}

/// A class file is not larger than this; what claims to be is not unpacked.
const MAX_CLASS: usize = 8 << 20;

fn unpack(zip: &[u8], entry: &Entry) -> Option<Vec<u8>> {
    let at = entry.header;
    if zip.get(at..at + 4) != Some(&[0x50, 0x4B, 0x03, 0x04]) || entry.size > MAX_CLASS {
        return None;
    }
    let start = at + 30 + le16(zip, at + 26)? + le16(zip, at + 28)?;
    let data = zip.get(start..start.checked_add(entry.packed)?)?;
    match entry.method {
        0 => Some(data.to_vec()),
        8 => miniz_oxide::inflate::decompress_to_vec_with_limit(data, MAX_CLASS).ok(),
        _ => None,
    }
}

/// The methods of the classes of a jar that implement steps, in the order of the jar.
pub fn steps(jar: &[u8]) -> Vec<Method> {
    let mut methods = Vec::new();
    for entry in entries(jar) {
        // The classes for other Java versions of a multi-release jar repeat the others.
        if !entry.name.ends_with(b".class") || entry.name.starts_with(b"META-INF/") {
            continue;
        }
        if let Some(class) = unpack(jar, &entry) {
            methods.extend(class_steps(&class));
        }
    }
    methods
}

/// A file of a zip archive by its name (a source file of a sources jar).
#[cfg(test)]
pub fn file(zip: &[u8], name: &str) -> Option<Vec<u8>> {
    let entry = entries(zip).into_iter().find(|e| e.name == name.as_bytes())?;
    unpack(zip, &entry)
}

/// The line (0-based) of a source file where the annotation of a step is: the line that has
/// the step as a text. Without it, the line above the first line of the method.
pub fn annotation_line(source: &str, text: &str, first_code_line: u32) -> u32 {
    let quoted = format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""));
    match source.lines().position(|line| line.contains(&quoted)) {
        Some(line) => line as u32,
        None => first_code_line.saturating_sub(2),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `integration/gauge/maven/library`, built by Maven: see its README.
    const JAR: &[u8] = include_bytes!("../tests/fixtures/shared-steps-1.0.0.jar");
    const SOURCES: &[u8] = include_bytes!("../tests/fixtures/shared-steps-1.0.0-sources.jar");

    #[test]
    fn the_steps_of_a_jar_are_read_from_its_classes_as_their_author_wrote_them() {
        let methods = steps(JAR);
        let told: Vec<(&str, Vec<&str>)> =
            methods.iter().map(|m| (m.name.as_str(), m.texts.iter().map(String::as_str).collect())).collect();
        assert_eq!(
            told,
            [
                ("open", vec!["Open the shop as <user>"]),
                ("close", vec!["Close the shop", "Shut the shop"]),
                ("unused", vec!["Never used anywhere <thing>"]),
            ]
        );
        assert!(methods.iter().all(|m| m.class == "com.acme.steps.SharedSteps"));
        assert!(methods.iter().all(|m| m.source == "com/acme/steps/SharedSteps.java"));
        assert!(methods[0].line > 0 && methods[0].line < methods[1].line, "{methods:?}");
    }

    #[test]
    fn the_source_of_a_class_is_in_the_sources_jar_and_the_step_on_its_line() {
        let methods = steps(JAR);
        let source = String::from_utf8(file(SOURCES, &methods[1].source).expect("the source file")).unwrap();
        let line = annotation_line(&source, "Shut the shop", methods[1].line);
        assert!(source.lines().nth(line as usize).unwrap().contains("@Step({\"Close the shop\", \"Shut the shop\"})"));
        // A step written another way in the source: the line above the method's code.
        assert_eq!(annotation_line("a\nb\nc\nd", "Nowhere", 4), 2);
        assert_eq!(file(SOURCES, "com/acme/Missing.java"), None);
    }

    #[test]
    fn what_is_not_a_jar_or_a_class_has_no_steps() {
        assert!(steps(b"not a zip").is_empty());
        assert!(steps(&JAR[..JAR.len() / 2]).is_empty());
        assert!(class_steps(b"\xCA\xFE\xBA\xBE Lcom/thoughtworks/gauge/Step; and nothing else").is_empty());
        let mut broken = JAR.to_vec();
        let middle = broken.len() / 3;
        broken[middle..middle + 40].fill(0xFF);
        let _ = steps(&broken);
    }
}

#[cfg(test)]
mod bench {
    /// `JARS=<folder> cargo test --release jar::bench -- --ignored --nocapture`
    #[test]
    #[ignore = "a measurement, not a check"]
    fn time_to_read_the_jars_of_a_folder() {
        let Ok(dir) = std::env::var("JARS") else { return };
        let start = std::time::Instant::now();
        let (mut bytes, mut found) = (0, 0);
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let jar = std::fs::read(entry.path()).unwrap();
            bytes += jar.len();
            found += super::steps(&jar).len();
        }
        println!("{} MiB of jars, {found} methods with steps, {:?}", bytes >> 20, start.elapsed());
    }
}
