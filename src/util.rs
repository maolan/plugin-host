use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicU32, Ordering};

pub struct SimpleMutex<T> {
    data: UnsafeCell<T>,
}

unsafe impl<T: Send> Send for SimpleMutex<T> {}
unsafe impl<T: Send> Sync for SimpleMutex<T> {}

impl<T> SimpleMutex<T> {
    pub fn new(data: T) -> Self {
        SimpleMutex {
            data: UnsafeCell::new(data),
        }
    }

    #[allow(clippy::mut_from_ref)]
    pub fn lock(&self) -> &mut T {
        unsafe { &mut *self.data.get() }
    }
}

#[derive(Debug)]
pub struct AtomicF32 {
    bits: AtomicU32,
}

impl AtomicF32 {
    pub fn new(value: f32) -> Self {
        Self {
            bits: AtomicU32::new(value.to_bits()),
        }
    }

    pub fn load(&self) -> f32 {
        f32::from_bits(self.bits.load(Ordering::Acquire))
    }

    pub fn store(&self, value: f32) {
        self.bits.store(value.to_bits(), Ordering::Release);
    }
}

pub struct AudioPort {
    pub buffer: std::sync::Arc<SimpleMutex<Vec<f32>>>,
    pub finished: std::sync::Arc<SimpleMutex<bool>>,
}

impl AudioPort {
    pub fn new(size: usize) -> Self {
        Self {
            buffer: std::sync::Arc::new(SimpleMutex::new(vec![0.0; size])),
            finished: std::sync::Arc::new(SimpleMutex::new(false)),
        }
    }

    pub fn setup(&self) {}

    pub fn process(&self) {}
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiEvent {
    pub frame: u32,
    pub data: Vec<u8>,
}

impl MidiEvent {
    pub fn new(frame: u32, data: Vec<u8>) -> Self {
        Self { frame, data }
    }
}

/// The file to load for a CLAP plugin. On macOS a `.clap` plugin is a bundle:
/// a folder whose program is `Contents/MacOS/<CFBundleExecutable>`. Opening
/// the folder itself fails ("dlopen failed"), so a bundle resolves to the
/// program inside it; anything else is used as given.
pub fn clap_library_path(path: &std::path::Path) -> std::path::PathBuf {
    if !path.is_dir() {
        return path.to_path_buf();
    }
    let macos = path.join("Contents").join("MacOS");
    if let Ok(plist) = std::fs::read_to_string(path.join("Contents").join("Info.plist"))
        && let Some(name) = plist_executable(&plist)
    {
        let program = macos.join(name);
        if program.is_file() {
            return program;
        }
    }
    std::fs::read_dir(&macos)
        .ok()
        .and_then(|entries| entries.flatten().map(|e| e.path()).find(|p| p.is_file()))
        .unwrap_or_else(|| path.to_path_buf())
}

/// CFBundleExecutable from a text (XML) Info.plist.
fn plist_executable(plist: &str) -> Option<&str> {
    let after = &plist
        [plist.find("<key>CFBundleExecutable</key>")? + "<key>CFBundleExecutable</key>".len()..];
    let start = after.find("<string>")? + "<string>".len();
    let end = after[start..].find("</string>")? + start;
    Some(after[start..end].trim())
}

#[cfg(test)]
mod clap_bundle_tests {
    use super::*;

    #[test]
    fn a_bundle_resolves_to_its_program() {
        let dir = std::env::temp_dir().join(format!("clap-bundle-{}", std::process::id()));
        let macos = dir.join("Thing.clap/Contents/MacOS");
        std::fs::create_dir_all(&macos).unwrap();
        std::fs::write(macos.join("Thing Program"), b"").unwrap();
        std::fs::write(macos.join("a-helper"), b"").unwrap();
        std::fs::write(
            dir.join("Thing.clap/Contents/Info.plist"),
            "<plist><dict><key>CFBundleExecutable</key>\n<string>Thing Program</string></dict></plist>",
        )
        .unwrap();
        let bundle = dir.join("Thing.clap");
        assert_eq!(clap_library_path(&bundle), macos.join("Thing Program"));
        // a plain file is used as given
        assert_eq!(
            clap_library_path(&macos.join("a-helper")),
            macos.join("a-helper")
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
